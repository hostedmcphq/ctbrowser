# Linux build and test box for the desktop work (docs/decisions/2026-12-07-desktop-tauri.md §4):
# Ubuntu 24.04, stable Rust, WebKitGTK 4.1 and the other Linux packages Tauri 2 needs, Node for the
# chrome's build and tests, and Xvfb with a window manager and a session bus to run the app
# without a screen. Built by tool/linux_dev.sh; the repo is mounted at /repo.
FROM ubuntu:24.04
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
      build-essential curl wget file ca-certificates pkg-config git xz-utils \
      libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev \
      xvfb xauth procps dbus-x11 openbox \
    && rm -rf /var/lib/apt/lists/*
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
ENV PATH=/root/.cargo/bin:$PATH
RUN rustup component add clippy rustfmt
# The Node the Mac builds with.
ARG NODE=26.13.1
RUN curl -sSfL "https://nodejs.org/dist/v$NODE/node-v$NODE-linux-$(dpkg --print-architecture | sed s/amd64/x64/).tar.xz" \
      | tar -xJ --strip-components=1 -C /usr/local
WORKDIR /repo
