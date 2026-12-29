# SPDX-License-Identifier: Apache-2.0
# From the top folder of the repository:
#   docker build -f crates/server/Dockerfile -t paceborne-server .
FROM rust:1-alpine AS build
RUN apk add --no-cache musl-dev
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p paceborne-server && mkdir /data

FROM scratch
COPY --from=build /src/target/release/paceborne-server /
COPY --from=build /src/LICENSE /src/NOTICE /
COPY --from=build --chown=65532:65532 /data /data
USER 65532:65532
ENV PACEBORNE_DATA=/data PACEBORNE_LISTEN=0.0.0.0:8080
VOLUME /data
EXPOSE 8080
HEALTHCHECK --interval=60s --timeout=5s CMD ["/paceborne-server", "check"]
ENTRYPOINT ["/paceborne-server"]
