#!/bin/bash
# Installs Ubuntu packages on a build machine: scripts/ci-apt.sh [apt-get options] PACKAGE...
#
# The mirror next to the build machines sometimes crawls at a few bytes a second. Nothing
# then times out by itself, and the job is stopped before its tests begin. Each try gets a few
# minutes; the next one uses Ubuntu's main server and keeps what was already downloaded.
set -euo pipefail
(( $# )) || { echo 'Usage: scripts/ci-apt.sh [apt-get options] PACKAGE...' >&2; exit 2; }
APT=(sudo timeout --kill-after=10 "${CI_APT_SECONDS:-240}" apt-get -o Acquire::Languages=none -o Acquire::Retries=3 -o Acquire::http::Timeout=20 -o DPkg::Lock::Timeout=60)
for try in 1 2 3; do
  # Only the download can be cut short. Unpacking never is: that would leave packages half set up.
  if "${APT[@]}" update && "${APT[@]}" install --download-only -y "$@"; then
    exec sudo env DEBIAN_FRONTEND=noninteractive apt-get -o DPkg::Lock::Timeout=60 install -y "$@"
  fi
  echo "::warning::Package download, try $try, did not finish. Using archive.ubuntu.com."
  for list in /etc/apt/apt-mirrors.txt /etc/apt/sources.list /etc/apt/sources.list.d/*; do
    [[ -f $list ]] && sudo sed -i 's#azure\.archive\.ubuntu\.com#archive.ubuntu.com#g' "$list"
  done
done
echo 'The packages could not be downloaded in three tries.' >&2
exit 1
