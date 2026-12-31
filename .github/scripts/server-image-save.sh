#!/usr/bin/env bash
set -euo pipefail

mkdir -p target/server-image-preview
docker image save notify-light-server:preview | gzip -1 > target/server-image-preview/notify-light-server-image.tar.gz
(
  cd target/server-image-preview
  sha256sum notify-light-server-image.tar.gz > SHA256SUMS
)
