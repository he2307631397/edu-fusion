# vision-service deployment

This module contains the initial server-side deployment layout for `vision-service`.
It is meant to be copied to an Ubuntu host deployment root, normally:

```text
/opt/edufusion/vision-service/
```

## Files

```text
deploy/vision-service/
├── docker-compose.prod.yml
├── .env.example
├── config/
│   └── vision-service.prod.toml
├── data/
│   ├── models/ocr/.gitkeep
│   └── tmp/.gitkeep
└── scripts/
    └── init-server-layout.sh
```

## Initialize a server layout

From the repository root on the server or release workstation:

```bash
deploy/vision-service/scripts/init-server-layout.sh
```

Or choose a different root:

```bash
deploy/vision-service/scripts/init-server-layout.sh --root /opt/edufusion/vision-service
```

The script creates this runtime layout:

```text
/opt/edufusion/vision-service/
├── docker-compose.prod.yml
├── .env
├── config/
│   └── vision-service.prod.toml
└── data/
    ├── models/ocr/
    └── tmp/
```

The script copies `.env.example` to `.env` only if `.env` does not already exist.
It does not write Docker Hub tokens, COS secrets, or model files.

## Configure

Edit `/opt/edufusion/vision-service/.env`:

```env
EDUFUSION_VISION_SERVICE_IMAGE=dcm4chee/edufusion:tagname
EDUFUSION_VISION_CONFIG_FILE=/opt/edufusion/vision-service/config/vision-service.prod.toml
EDUFUSION_OCR_MODEL_DIR=/opt/edufusion/vision-service/data/models/ocr
EDUFUSION_VISION_TMP_DIR=/opt/edufusion/vision-service/data/tmp
```

COS is enabled in `config/vision-service.prod.toml`, not by a startup command environment variable. Keep the default startup-safe setting when COS is not ready:

```toml
[cos]
enabled = false

[region_recognition]
enabled = false
```

To enable COS-backed batch region recognition, edit `config/vision-service.prod.toml` before starting:

```toml
[cos]
enabled = true
region = "ap-chengdu"
bucket = "your-bucket-1234567890"

[region_recognition]
enabled = true
```

Then set COS secrets in `.env`:

```env
EDUFUSION_COS_SECRET_ID=...
EDUFUSION_COS_SECRET_KEY=...
```

The Compose startup command is the same either way. Compose reads `.env` automatically from the deployment root.

Put `manifest.json` and the referenced `.focrq` model files in:

```text
/opt/edufusion/vision-service/data/models/ocr
```

`vision-service.prod.toml` uses container paths for OCR models:

```toml
[models.ocr]
dirs = ["/models/ocr"]
manifest_path = "/models/ocr/manifest.json"
```

Compose mounts the host model directory to `/models/ocr` read-only.
Franken OCR's upstream default cache fallback is normally `~/.cache/franken_ocr/models`, but production should prefer the explicit deployment-root model directory.

## Run

```bash
cd /opt/edufusion/vision-service
docker compose -f docker-compose.prod.yml config
docker compose -f docker-compose.prod.yml pull
docker compose -f docker-compose.prod.yml up -d
docker compose -f docker-compose.prod.yml logs -f vision-service
```
