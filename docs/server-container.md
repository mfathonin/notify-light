# Server container preview

The development server is packaged as a Linux AMD64 Docker image with a
non-root UID and a read-only root filesystem. It starts the server in the
foreground. The server's loopback-only listener requires Linux Docker host
networking. Ordinary bridge port publishing cannot expose a process bound
to loopback inside the container.

## Download the preview

An explicitly dispatched server-image workflow saves one image artifact
for three days. The workflow must first exist on the default branch.
GitHub sign-in and `gh` are required to download it. Select the successful
dispatched run for the reviewed revision, then on the Docker host:

```sh
gh run download RUN_ID --repo mfathonin/notify-light \
  --name notify-light-server-image-COMMIT_SHA
sha256sum -c SHA256SUMS
docker load -i notify-light-server-image.tar.gz
```

Use the full commit SHA shown in the artifact name and replace `RUN_ID`.
The checksum catches corruption. GitHub artifact access and the reviewed
workflow are the preview trust boundary. This preview is not a signed
release image. No image is published automatically.

## Run the server

Use a dedicated test directory, then create an empty private state directory
owned by UID and GID 10001 on the Docker host. The exact method depends on
your host permissions. Do not change ownership of existing production data.
Create a readable `config/server.toml` under the test directory:

```toml
listen = "127.0.0.1:8080"
database = "/state/events.sqlite"
```

Set `SERVER_DIR` to the absolute path of this test directory, then:

```sh
docker run -d --name notify-light-server-preview \
  --network host --read-only --cap-drop ALL --security-opt no-new-privileges \
  --mount "type=bind,src=$SERVER_DIR/config,dst=/config,readonly" \
  --mount "type=bind,src=$SERVER_DIR/state,dst=/state" \
  notify-light-server:preview
curl --fail --silent --show-error http://127.0.0.1:8080/healthz
```

Run curl on the Docker host. Use a different loopback port if 8080 is in
use. Verify `docker logs notify-light-server-preview` and the UID/mode on
the state directory if startup fails. The process uses UID 10001 and the
database parent must have mode 0700. Bind-mount token files readable by
that UID and refer to their container paths in producer configuration.

For development from another machine, use SSH local forwarding to the
Docker host's loopback listener. Avoid exposing the plaintext development
endpoint to the network. Device enrollment and agent delivery are being
developed separately.

Stop the preview using `docker stop notify-light-server-preview`. The
state directory remains on the host for restart and backup. Remove the
container only after recording any data needed from it. Re-run with the
same state mount to reopen the database. An earlier compatible image can
be started with that mount after stopping the current container; retain a
backup and confirm database compatibility before rollback.
