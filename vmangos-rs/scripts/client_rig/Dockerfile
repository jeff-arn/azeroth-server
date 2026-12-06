# Headless 1.12.1 client rig for nautilus (Colima, aarch64).
#
# Successor scheme to the lost OrbStack wow-rig-arm VM (see
# ../orb_client_drive.py): Box64 + Wine WoW64 + Xvfb + xdotool,
# but reproducible from this file instead of a pet VM.
#
# Box64 comes from the box64-debs apt repo, not a source build:
# compiling box64's generated gtkclass.c OOM-kills cc1 inside the
# default 2 GB Colima VM even at -j2/-O2 (observed twice).
#
# Build:  docker build -t azeroth/wow-rig vmangos-rs/scripts/client_rig
# The client itself is NOT in the image; it is mounted at runtime.
FROM ubuntu:24.04

ARG WINE_TARBALL=wine-10.0-amd64-wow64.tar.xz
ARG WINE_URL=https://github.com/Kron4ek/Wine-Builds/releases/download/10.0/wine-10.0-amd64-wow64.tar.xz

ENV DEBIAN_FRONTEND=noninteractive

# Runtime deps: X virtual display + input/screenshot tools, Mesa
# software GL (llvmpipe), and the native libs box64 wraps for wine.
RUN apt-get update && apt-get install -y --no-install-recommends \
      ca-certificates curl gnupg xz-utils \
      xvfb xdotool x11-utils imagemagick \
      libgl1-mesa-dri libglx-mesa0 libegl-mesa0 libglu1-mesa mesa-utils \
      libfreetype6 fontconfig fonts-dejavu-core \
      libxcursor1 libxfixes3 libxi6 libxrandr2 libxinerama1 \
      libxcomposite1 libxdamage1 libxext6 libxss1 libxxf86vm1 \
      libxrender1 libxkbfile1 libxshmfence1 \
      libsdl2-2.0-0 libusb-1.0-0 libvulkan1 libopenal1 libdbus-1-3 \
      libasound2t64 libpulse0 \
      procps psmisc iproute2 \
    && rm -rf /var/lib/apt/lists/*

# ALSA null sink so the client never blocks on audio device probing.
RUN printf 'pcm.!default { type null }\nctl.!default { type null }\n' > /etc/asound.conf

# Box64 (prebuilt debs for arm64).
RUN curl -fsSL https://ryanfortner.github.io/box64-debs/box64.list \
      -o /etc/apt/sources.list.d/box64.list \
    && curl -fsSL https://ryanfortner.github.io/box64-debs/KEY.gpg \
      | gpg --dearmor -o /etc/apt/trusted.gpg.d/box64-debs-archive-keyring.gpg \
    && apt-get update && apt-get install -y --no-install-recommends box64 \
    && rm -rf /var/lib/apt/lists/*

# Kron4ek Wine WoW64 build (x86_64 binaries; run via box64).
RUN curl -fsSL "${WINE_URL}" -o /tmp/wine.tar.xz \
    && mkdir -p /opt/wine && tar -xJf /tmp/wine.tar.xz -C /opt/wine --strip-components=1 \
    && rm /tmp/wine.tar.xz

RUN for tool in wine wineserver wineboot winecfg wineconsole winefile \
      winepath regedit regsvr32 msiexec; do \
      printf '#!/bin/sh\nexec box64 /opt/wine/bin/%s "$@"\n' "$tool" \
        > "/usr/local/bin/$tool"; \
      chmod +x "/usr/local/bin/$tool"; \
    done

ENV DISPLAY=:99 \
    WINEPREFIX=/rig/wineprefix \
    WINEDEBUG=-all \
    WINEDLLOVERRIDES="mscoree,mshtml=" \
    LIBGL_ALWAYS_SOFTWARE=1 \
    GALLIUM_DRIVER=llvmpipe \
    BOX64_NOBANNER=1

WORKDIR /rig
COPY entrypoint.sh /usr/local/bin/rig-entrypoint
RUN chmod +x /usr/local/bin/rig-entrypoint

ENTRYPOINT ["rig-entrypoint"]
CMD ["bash"]
