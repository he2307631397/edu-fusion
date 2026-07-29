#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'USAGE'
Usage: deploy/vision-service/scripts/init-server-layout.sh [--root /opt/edufusion/vision-service]

Creates the Ubuntu deployment layout for vision-service and copies the module's
initial Docker Compose, env example, and TOML config into it.

The script does not write secrets. Edit <root>/.env after it finishes.
USAGE
}

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
module_dir="$(cd "$script_dir/.." && pwd)"
deploy_root="/opt/edufusion/vision-service"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --root)
      [[ $# -ge 2 ]] || { echo "missing value for --root" >&2; exit 2; }
      deploy_root="$2"
      shift 2
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "unknown argument: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

mkdir -p "$deploy_root/config" "$deploy_root/data/models/ocr" "$deploy_root/data/tmp"

install -m 0644 "$module_dir/docker-compose.prod.yml" "$deploy_root/docker-compose.prod.yml"
install -m 0644 "$module_dir/config/vision-service.prod.toml" "$deploy_root/config/vision-service.prod.toml"

if [[ ! -f "$deploy_root/.env" ]]; then
  install -m 0600 "$module_dir/.env.example" "$deploy_root/.env"
else
  echo "keeping existing $deploy_root/.env" >&2
fi

cat <<EOF
vision-service deployment layout is ready:
  $deploy_root

Next steps:
  1. Put manifest.json and .focrq model files in:
     $deploy_root/data/models/ocr
  2. Edit:
     $deploy_root/.env
     $deploy_root/config/vision-service.prod.toml
  3. Start:
     cd $deploy_root
     docker compose -f docker-compose.prod.yml config
     docker compose -f docker-compose.prod.yml pull
     docker compose -f docker-compose.prod.yml up -d
EOF
