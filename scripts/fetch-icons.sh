#!/usr/bin/env bash
#
# fetch-icons.sh — download Azure, GCP, CNCF, and Kubernetes resource icons
#                  into icons/<vendor>/
#
#   ./scripts/fetch-icons.sh                 # fetch all missing sets
#   ./scripts/fetch-icons.sh azure k8s       # fetch a subset
#   ./scripts/fetch-icons.sh --force         # re-fetch even if already present
#
# AWS icons are vendored separately and are not touched by this script.
# Existing vendor dirs are skipped unless --force is passed.

set -euo pipefail

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
icons_dir="$repo_root/icons"
work_dir="$(mktemp -d -t logi-fetch.XXXXXX)"
trap 'rm -rf "$work_dir"' EXIT

# Real URLs verified via HEAD checks. If Microsoft bumps to V24+, update here.
AZURE_ZIP="https://arch-center.azureedge.net/icons/Azure_Public_Service_Icons_V23.zip"
GCP_ZIP="https://cloud.google.com/icons/files/google-cloud-icons.zip"
CNCF_REPO="https://github.com/cncf/artwork.git"
K8S_REPO="https://github.com/kubernetes/community.git"

should_fetch() {
  [ "${force:-0}" = 1 ] && return 0
  [ ! -d "$1" ] && return 0
  [ -z "$(ls -A "$1" 2>/dev/null)" ] && return 0
  return 1
}

count_files() { find "$1" -type f \( -name '*.svg' -o -name '*.png' \) | wc -l | tr -d ' '; }

fetch_azure() {
  local target="$icons_dir/azure"
  if ! should_fetch "$target"; then
    echo "azure  : already present ($(count_files "$target") files) — skip"
    return
  fi
  echo "azure  : downloading $(basename "$AZURE_ZIP")..."
  local zip="$work_dir/azure.zip"
  curl -fsSL -o "$zip" "$AZURE_ZIP"
  rm -rf "$target"; mkdir -p "$target"
  ( cd "$target" && unzip -q "$zip" )
  echo "azure  : extracted $(count_files "$target") files"
}

fetch_gcp() {
  local target="$icons_dir/gcp"
  if ! should_fetch "$target"; then
    echo "gcp    : already present ($(count_files "$target") files) — skip"
    return
  fi
  echo "gcp    : downloading google-cloud-icons.zip..."
  local zip="$work_dir/gcp.zip"
  curl -fsSL -o "$zip" "$GCP_ZIP"
  rm -rf "$target"; mkdir -p "$target"
  ( cd "$target" && unzip -q "$zip" )
  echo "gcp    : extracted $(count_files "$target") files"
}

fetch_cncf() {
  local target="$icons_dir/cncf"
  if ! should_fetch "$target"; then
    echo "cncf   : already present ($(count_files "$target") files) — skip"
    return
  fi
  echo "cncf   : sparse-clone of $CNCF_REPO (icons only)..."
  local clone="$work_dir/cncf"
  # Partial clone + sparse-checkout: only blobs under projects/*/icon/** are fetched.
  git clone --depth 1 --filter=blob:none --sparse --no-checkout "$CNCF_REPO" "$clone" >/dev/null 2>&1
  ( cd "$clone"
    git sparse-checkout set --no-cone 'projects/*/icon/**' >/dev/null
    git checkout >/dev/null 2>&1
  )
  rm -rf "$target"; mkdir -p "$target"
  # Flatten to icons/cncf/<project>/<files>, dropping the icon/{color,black,white} layer
  # so logi just sees `<project>-icon-color.svg` etc. at one level.
  find "$clone/projects" -type d -name icon | while IFS= read -r d; do
    project="$(basename "$(dirname "$d")")"
    mkdir -p "$target/$project"
    find "$d" -type f \( -name '*.svg' -o -name '*.png' \) -exec cp {} "$target/$project/" \;
  done
  echo "cncf   : extracted $(count_files "$target") files across $(find "$target" -mindepth 1 -maxdepth 1 -type d | wc -l | tr -d ' ') projects"
}

# Map kubectl-style short names to full Kubernetes resource names so that
# `logi deployment` resolves deploy.svg, `logi statefulset` resolves sts.svg,
# and so on. Unmapped names pass through.
# Map kubectl-style short names to dash-separated full resource names. Dashes
# matter: they become word boundaries in logi's matcher, so initials lookup
# (e.g. `logi hpa` -> "horizontal pod autoscaler") works. Single-word names
# stay single (pod, secret, node, job).
k8s_long_name() {
  case "$1" in
    deploy) echo deployment ;;
    svc) echo service ;;
    ds) echo daemon-set ;;
    sts) echo stateful-set ;;
    rs) echo replica-set ;;
    ing) echo ingress ;;
    ns) echo namespace ;;
    cm) echo config-map ;;
    pv) echo persistent-volume ;;
    pvc) echo persistent-volume-claim ;;
    sc) echo storage-class ;;
    sa) echo service-account ;;
    ep) echo endpoints ;;
    rb) echo role-binding ;;
    c-role) echo cluster-role ;;
    crb) echo cluster-role-binding ;;
    hpa) echo horizontal-pod-autoscaler ;;
    netpol) echo network-policy ;;
    psp) echo pod-security-policy ;;
    limits) echo limit-range ;;
    quota) echo resource-quota ;;
    vol) echo volume ;;
    c-job) echo cron-job ;;
    api) echo api-server ;;
    c-c-m) echo cloud-controller-manager ;;
    c-m) echo controller-manager ;;
    k-proxy) echo kube-proxy ;;
    sched) echo scheduler ;;
    *) echo "$1" ;;
  esac
}

fetch_k8s() {
  local target="$icons_dir/k8s-resources"
  if ! should_fetch "$target"; then
    echo "k8s    : already present ($(count_files "$target") files) — skip"
    return
  fi
  echo "k8s    : sparse-clone of $K8S_REPO (icons/svg only)..."
  local clone="$work_dir/k8s"
  git clone --depth 1 --filter=blob:none --sparse --no-checkout "$K8S_REPO" "$clone" >/dev/null 2>&1
  ( cd "$clone"
    git sparse-checkout set --no-cone 'icons/svg/**' >/dev/null
    git checkout >/dev/null 2>&1
  )
  rm -rf "$target"; mkdir -p "$target"
  # Take labeled variants only (the colored hex tiles with text labels — the
  # form people recognize from Kubernetes diagrams). Rename to long form and
  # prefix with k8s- so they're searchable by full resource name.
  find "$clone/icons/svg" -path '*/labeled/*' -name '*.svg' | while IFS= read -r f; do
    short="$(basename "$f" .svg)"
    short="${short%-128}"   # strip any -128 size suffix if present
    long="$(k8s_long_name "$short")"
    cp "$f" "$target/k8s-${long}.svg"
  done
  echo "k8s    : extracted $(count_files "$target") files"
}

usage() {
  cat <<'EOF'
fetch-icons.sh — download Azure, GCP, and CNCF icon sets into icons/<vendor>/

  ./scripts/fetch-icons.sh              # fetch all missing sets
  ./scripts/fetch-icons.sh azure cncf   # fetch a subset
  ./scripts/fetch-icons.sh --force      # re-fetch even if already present
EOF
}

force=0
sets=()
for a in "$@"; do
  case "$a" in
    -h | --help) usage; exit 0 ;;
    -f | --force) force=1 ;;
    azure | gcp | cncf | k8s) sets+=("$a") ;;
    *) echo "fetch-icons: unknown arg: $a" >&2; usage; exit 1 ;;
  esac
done
if [ "${#sets[@]}" -eq 0 ]; then sets=(azure gcp cncf k8s); fi

for s in "${sets[@]}"; do "fetch_$s"; done
echo "done."
