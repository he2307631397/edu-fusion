#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'USAGE'
Usage:
  scripts/docker-build-push-vision-service.sh [--push] [--platform linux/amd64] <image-ref>

Examples:
  scripts/docker-build-push-vision-service.sh mydockerhub/edufusion-vision-service:latest
  scripts/docker-build-push-vision-service.sh --push mydockerhub/edufusion-vision-service:2026-07-29
  scripts/docker-build-push-vision-service.sh --push dcm4chee/edufusion:tagname

Docker Hub authentication:
  This script never accepts or stores Docker Hub passwords.
  Login once before pushing:
    docker login

  Or use a Docker Hub access token through stdin:
    echo "$DOCKERHUB_TOKEN" | docker login -u "$DOCKERHUB_USERNAME" --password-stdin

Required local source layout for franken-ocr builds:
  <workspace-parent>/
  ├── edu-fusion/
  ├── franken_ocr/
  └── asupersync/

The script creates a temporary Docker build context with the three sibling
checkouts preserved. That lets Cargo resolve franken_ocr and asupersync through
the same relative paths used by local development without storing secrets,
models, or Docker Hub credentials in the repository.
USAGE
}

push_image=0
platform="linux/amd64"
image_ref=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --push)
      push_image=1
      shift
      ;;
    --platform)
      if [[ $# -lt 2 ]]; then
        echo "--platform requires a value, for example linux/amd64" >&2
        exit 2
      fi
      platform="$2"
      shift 2
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    --*)
      echo "unknown option: $1" >&2
      usage >&2
      exit 2
      ;;
    *)
      if [[ -n "$image_ref" ]]; then
        echo "unexpected extra argument: $1" >&2
        usage >&2
        exit 2
      fi
      image_ref="$1"
      shift
      ;;
  esac
done

if [[ -z "$image_ref" ]]; then
  echo "missing required image ref" >&2
  usage >&2
  exit 2
fi

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "$script_dir/.." && pwd)"
workspace_parent="$(cd "$repo_root/.." && pwd)"
repo_name="$(basename "$repo_root")"

if [[ "$repo_name" != "edu-fusion" ]]; then
  echo "warning: repository directory is '$repo_name', expected 'edu-fusion' for documented cloud layout" >&2
fi

for required_dir in "$repo_root" "$workspace_parent/franken_ocr" "$workspace_parent/asupersync"; do
  if [[ ! -d "$required_dir" ]]; then
    cat >&2 <<EOF
missing required directory: $required_dir

Expected sibling source layout:
  $workspace_parent/edu-fusion
  $workspace_parent/franken_ocr
  $workspace_parent/asupersync
EOF
    exit 1
  fi
done

if ! command -v docker >/dev/null 2>&1; then
  echo "docker command not found" >&2
  exit 1
fi

if ! command -v rsync >/dev/null 2>&1; then
  echo "rsync command not found" >&2
  exit 1
fi

build_context="$(mktemp -d "${TMPDIR:-/tmp}/edufusion-vision-docker.XXXXXX")"
cleanup() {
  rm -rf "$build_context"
}
trap cleanup EXIT

copy_checkout() {
  local source_dir="$1"
  local dest_dir="$2"
  mkdir -p "$dest_dir"
  rsync -a \
    --exclude '.git' \
    --exclude 'target' \
    --exclude '.DS_Store' \
    --exclude 'services/vision-service/.env' \
    "$source_dir/" "$dest_dir/"
}

copy_checkout "$repo_root" "$build_context/edu-fusion"
copy_checkout "$workspace_parent/franken_ocr" "$build_context/franken_ocr"
copy_checkout "$workspace_parent/asupersync" "$build_context/asupersync"

cat >"$build_context/Dockerfile.vision-service" <<'DOCKERFILE'
FROM rust:1-bookworm AS builder
WORKDIR /workspace/edu-fusion
COPY edu-fusion /workspace/edu-fusion
COPY franken_ocr /workspace/franken_ocr
COPY asupersync /workspace/asupersync
RUN cargo build --locked --release -p vision-service --features franken-ocr

FROM debian:bookworm-slim
RUN useradd --system --create-home --home-dir /nonexistent --shell /usr/sbin/nologin edufusion \
    && mkdir -p /etc/edufusion /tmp/edufusion/vision-service /models/ocr \
    && chown -R edufusion:edufusion /tmp/edufusion
COPY --from=builder /workspace/edu-fusion/target/release/vision-service /usr/local/bin/vision-service
COPY edu-fusion/services/vision-service/config/vision-service.example.toml /etc/edufusion/vision-service.toml
USER edufusion
EXPOSE 3000
ENTRYPOINT ["vision-service"]
CMD ["--config", "/etc/edufusion/vision-service.toml"]
DOCKERFILE

echo "Building $image_ref for $platform from temporary context $build_context"
docker buildx build \
  --platform "$platform" \
  --load \
  -f "$build_context/Dockerfile.vision-service" \
  -t "$image_ref" \
  "$build_context"

if [[ "$push_image" -eq 1 ]]; then
  if ! docker info >/dev/null 2>&1; then
    echo "docker daemon is not available" >&2
    exit 1
  fi

  echo "Pushing $image_ref"
  docker push "$image_ref"
else
  echo "Built $image_ref"
  echo "Run with --push after docker login to push it to Docker Hub."
fi
