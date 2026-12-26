#!/bin/sh
# Container build, the same one CI uses. Only needs Docker.
#   scripts/build.sh test        fmt, clippy, tests and the dependency check
#   scripts/build.sh image       runtime image for this machine (ecowitt_exporter:dev)
#   scripts/build.sh binaries    every release binary into ./out
set -eu
cd "$(dirname "$0")/.."

export DOCKER_BUILDKIT=1
VERSION="${VERSION:-dev}"
COMMIT="${COMMIT:-$(git rev-parse --short HEAD 2>/dev/null || echo unknown)}"
ARGS="--build-arg VERSION=$VERSION --build-arg COMMIT=$COMMIT"

case "${1:-}" in
test)
	echo "running fmt, clippy, tests and the dependency check ..."
	docker build --progress=plain --target test . >/dev/null
	echo "tests passed"
	;;
image)
	# shellcheck disable=SC2086
	echo "building image ..."
	docker build --progress=quiet $ARGS -t "ecowitt_exporter:$VERSION" . >/dev/null
	echo "built image ecowitt_exporter:$VERSION"
	echo "run it with:"
	echo "  docker run --rm -p 127.0.0.1:9877:9877 -e ECOWITT_URL=\"http://192.168.1.50\" ecowitt_exporter:$VERSION"
	;;
binaries)
	rm -rf out && mkdir out
	for p in linux/amd64 linux/arm64 linux/arm/v7 windows/amd64; do
		name="ecowitt_exporter-$(echo "$p" | sed 's|arm/v7|armv7|; s|/|-|')"
		ext=""; [ "${p%%/*}" = windows ] && ext=".exe"
		tmp="$(mktemp -d)"
		# shellcheck disable=SC2086
		echo "building $p ..."
		docker build --progress=quiet $ARGS --target binaries --platform "$p" --output "$tmp" . >/dev/null
		mv "$tmp/ecowitt_exporter" "out/$name$ext"
		rmdir "$tmp"
	done
	echo
	echo "Built $VERSION ($COMMIT) into $(pwd)/out:"
	for f in out/*; do
		printf '  %s  (%s)\n' "$(pwd)/$f" "$(du -h "$f" | cut -f1 | tr -d ' ')"
	done
	;;
*)
	echo "usage: $0 test|image|binaries" >&2
	exit 2
	;;
esac
