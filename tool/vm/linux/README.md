# The snap test VM (Ubuntu 24.04 arm64 in UTM)

Throwaway: made for a snap build and its install test, deleted afterwards. Nothing secret is in
this folder; the VM's key, its SSH config and the disk live in `~/.appstoreconnect/ctbrowser-stores/vm/`.

1. Key: `ssh-keygen -t ed25519 -N '' -f ~/.appstoreconnect/ctbrowser-stores/vm/key`.
2. Disk: Ubuntu's `noble-server-cloudimg-arm64.img` (qcow2; check its SHA256 against
   `cloud-images.ubuntu.com/noble/current/SHA256SUMS`), grown to 40 GiB with `qemu-img resize`
   (UTM's own qemu-img is a library, so run it in a throwaway container:
   `docker run --rm -v "$PWD":/w alpine sh -c 'apk add qemu-img && qemu-img resize /w/noble.qcow2 40G'`).
3. Seed: `user-data.template` with `{{PUBKEY}}` filled, a `meta-data` with `instance-id` and
   `local-hostname`, then `hdiutil makehybrid -iso -joliet -default-volume-name cidata -o seed.iso seed`.
4. VM: UTM, QEMU, aarch64, UEFI, 6 GiB, 4 cores, both images as **VirtIO** drives (a seed on USB
   is found too late and cloud-init does not run), emulated network with 127.0.0.1:2223 → 22.
   The `ptty` serial port shows the boot log in a new `/dev/ttys*`.
5. In the VM: `sudo snap install snapcraft --classic`; the tree as a `git archive` (never `.git`);
   `sudo -E env CT_SNAP_FEATURES=e2e CT_VERSION=<x.y.z> HOME=$HOME snapcraft pack --destructive-mode`;
   then `tool/snap_smoke.sh ctbrowser_<x.y.z>_arm64.snap`. The VM needs `xdg-desktop-portal` and
   `xdg-desktop-portal-gtk` (a desktop has them): without them GTK in a snap waits about three
   minutes for the portal before its first window. `snap run` needs the person's own session bus
   (`/run/user/<uid>/bus`), not one from `dbus-run-session`; the script sees to it.
6. Delete the VM by its UUID only (`utmctl delete <uuid>`), and the folder above.

The owner's own UTM VMs (`Windows`, `Linux`) are never touched.
