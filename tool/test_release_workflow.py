#!/usr/bin/env python3
"""The release workflow's store jobs (docs/superpowers/specs/2026-12-26-desktop-msstore-snap-design.md):
a desktop-v tag publishes every store once all its builds passed, publishing rebuilds nothing, and
store secrets never sit next to code that builds. Text checks, no YAML library."""

import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
TEXT = (ROOT / ".github/workflows/desktop-release.yml").read_text()
BUILDS = ["npm ", "npx ", "cargo ", "build_msix", "build_mas", "snapcraft pack", "snap_smoke",
          "msix_smoke", "rustup"]


def jobs() -> dict[str, str]:
    body = TEXT.split("\njobs:\n", 1)[1]
    parts = re.split(r"(?m)^  ([a-z]+):\n", body)
    return dict(zip(parts[1::2], parts[2::2]))


def steps(job: str) -> list[str]:
    return re.split(r"(?m)^      - ", jobs()[job])[1:]


def condition(job: str) -> str:
    m = re.search(r"(?m)^    if: (.+)$", jobs()[job])
    return m.group(1) if m else ""


def step_if(step: str) -> str:
    m = re.search(r"(?m)^        if: (.+)$", step)
    return m.group(1) if m else ""


class Release(unittest.TestCase):
    def test_store_jobs_run_on_a_pushed_tag_or_a_chosen_repeat(self):
        for job, store in [("mas", "mac"), ("msstore", "windows"), ("snapstore", "snap")]:
            c = condition(job)
            self.assertIn("github.ref_type == 'tag'", c, job)
            self.assertIn("github.event_name == 'push'", c, job)
            self.assertIn(f"inputs.repeat == '{store}'", c, job)
            self.assertIn("inputs.repeat == 'all'", c, job)

    def test_build_jobs_publish_nothing(self):
        mas = "".join(steps("mas"))
        self.assertIn("asc_mac.py upload", mas)
        self.assertIn("--platform mac --commit", mas)
        self.assertNotIn("asc_mac.py finish", mas)
        self.assertNotIn("mac-release", mas)
        self.assertNotIn("msstore_submit.py --commit", "".join(steps("msstore")).replace("--commit-pending", ""))
        self.assertIn("--no-commit", "".join(steps("msstore")))
        snapstore = "".join(steps("snapstore"))
        self.assertNotIn("snapcraft upload", snapstore)
        self.assertNotIn("SNAPCRAFT_STORE_CREDENTIALS", snapstore)

    def test_publish_rebuilds_nothing(self):
        self.assertNotIn("promote", jobs())
        self.assertNotIn("msstore_commit", TEXT)
        self.assertNotIn("snap_stable", TEXT)
        body = "".join(steps("publish"))
        self.assertIn("msstore_submit.py --commit-pending", body)
        self.assertIn("snapcraft upload", body)
        self.assertIn("--release=edge,stable", body)
        self.assertIn("asc_mac.py finish --platform mac", body)
        for word in BUILDS:
            self.assertNotIn(word, body, word)

    def test_publish_needs_every_build(self):
        self.assertIn("    needs: [mas, msstore, snapstore]\n", jobs()["publish"])
        c = condition("publish")
        self.assertIn("github.ref_type == 'tag'", c)
        self.assertIn("!cancelled()", c)
        # Only success counts: a build that never got a runner is neither failed nor cancelled to
        # `needs` (the mobile dry run, 30 December 2026). A store this run did not choose (another
        # store's repeat) is the only one that may be missing.
        for job, name in [("mas", "mac"), ("msstore", "windows"), ("snapstore", "snap")]:
            self.assertIn(f"(needs.{job}.result == 'success' || (github.event_name != 'push' && inputs.repeat != '{name}' && inputs.repeat != 'all'))", c, job)
        self.assertNotIn("contains(needs", c)
        # A repeat builds one store's package: publish sends only what this run built.
        for word, job in [("--commit-pending", "msstore"), ("snapcraft upload", "snapstore"),
                          ("asc_mac.py finish", "mas")]:
            step = next(s for s in steps("publish") if word in s)
            self.assertIn(f"needs.{job}.result == 'success'", step_if(step), word)

    def test_a_busy_microsoft_store_holds_back_only_windows(self):
        # Windows 1.0.0 was in certification on 29 December 2026: the next tag's draft step finds
        # the Store busy. The Mac app and the snaps still go out; publish goes red for Windows.
        self.assertIn("      draft: ${{ steps.draft.outputs.draft }}\n", jobs()["msstore"])
        draft = next(s for s in steps("msstore") if "--no-commit" in s)
        self.assertIn("id: draft", draft)
        self.assertIn('3) echo "draft=busy"', draft)
        self.assertIn('0) echo "draft=yes"', draft)
        commit = next(s for s in steps("publish") if "--commit-pending" in s)
        self.assertIn("needs.msstore.outputs.draft == 'yes'", step_if(commit))
        held = [s for s in steps("publish") if "needs.msstore.outputs.draft == 'busy'" in step_if(s)]
        self.assertEqual(len(held), 1)
        self.assertIn("exit 1", held[0])
        self.assertIn("repeat", held[0])

    def test_store_secrets_never_sit_next_to_a_build(self):
        for job in ["msstore", "snapstore", "publish"]:
            for step in steps(job):
                if "secrets." in step:
                    for word in BUILDS:
                        self.assertNotIn(word, step, f"{job}: {word}")

    def test_a_branch_run_can_set_the_windows_package_version(self):
        # The first Store submission is made by hand with a package of the release's version
        # (28 December 2026), while tauri.conf.json keeps 0.1.0 and a tag gives the version.
        self.assertIn("\n      msix_version:\n", TEXT)
        pkg = next(s for s in steps("windows") if "build_msix" in s)
        self.assertIn("MSIX_VERSION: ${{ inputs.msix_version }}", pkg)
        self.assertNotIn("${{ inputs.msix_version }}", pkg.split("run: |", 1)[1])
        self.assertIn("'^\\d+\\.\\d+\\.\\d+$'", pkg)

    def test_the_amd64_e2e_keeps_each_modes_log_and_can_run_chosen_modes(self):
        # The first amd64 run (28 December 2026) failed four modes with stderr thrown away, and
        # each try took the whole list (75 minutes).
        self.assertIn("\n      e2e_modes:\n", TEXT)
        e2e = next(s for s in steps("snap") if "desktop_e2e.sh" in s)
        self.assertIn("E2E_MODES: ${{ inputs.e2e_modes }}", e2e)
        self.assertNotIn("${{ inputs.e2e_modes }}", e2e.split("run: |", 1)[1])
        self.assertIn("CT_E2E_LOGS", e2e)
        logs = [s for s in steps("snap") if "upload-artifact" in s and "e2e-logs" in s]
        self.assertEqual(len(logs), 1)
        self.assertIn("if: failure()", logs[0])

    def test_the_amd64_e2e_says_its_screen_has_no_gpu(self):
        # Xvfb draws with the CPU: on the 4-core runner a tab's first frame took 208 ms at p50
        # (28 December 2026) while the page answered in 8 ms. G3's frame time is for real screens.
        e2e = next(s for s in steps("snap") if "desktop_e2e.sh" in s)
        self.assertIn('CT_E2E_NO_GPU: "1"', e2e)

    def test_the_amd64_e2e_has_gstreamers_video_plugins(self):
        # datasaver plays an H.264 clip: without libav's decoder and plugins-bad's fakevideosink
        # its video never played on the runner (28 December 2026); the Linux Docker image had them.
        tools = next(s for s in steps("snap") if "apt-get install" in s)
        for plugin in ("gstreamer1.0-plugins-good", "gstreamer1.0-plugins-bad",
                       "gstreamer1.0-libav", "gstreamer1.0-gl"):
            self.assertIn(plugin, tools)

    def test_the_amd64_e2e_frees_its_debug_build_before_the_snaps(self):
        # Its clippy, test and e2e builds and then two release snaps filled the runner's disk: ld
        # died with a bus error linking the release snap (28 December 2026). arm64 runs no e2e.
        e2e = next(s for s in steps("snap") if "desktop_e2e.sh" in s)
        free = "rm -rf apps/desktop/src-tauri/target"
        self.assertIn(free, e2e)
        self.assertLess(e2e.index("desktop_e2e.sh $E2E_MODES"), e2e.index(free))

    def test_a_branch_run_can_take_the_microsoft_store_screenshots(self):
        # Partner Center takes PNGs of at least 1366×768 per language (28 December 2026); only a
        # Windows machine draws the Windows app, and the runner is the one we have.
        self.assertIn("\n      windows_shots:\n", TEXT)
        shots = next(s for s in steps("windows") if "windows_store_shots.ps1" in s)
        self.assertIn("if: inputs.windows_shots", shots)
        raw = [s for s in steps("windows") if "upload-artifact" in s and "windows-shots" in s]
        self.assertEqual(len(raw), 1)
        self.assertIn("inputs.windows_shots", raw[0])
        # The packages come first: a failed shot never holds back the MSIX.
        names = steps("windows")
        self.assertLess(names.index(next(s for s in names if "build_msix" in s)), names.index(shots))

    def test_every_job_that_runs_npm_sets_up_node_26(self):
        # The first snap run (28 December 2026) ran the desktop tests on the runner's own Node 22,
        # whose test runner takes no folder (`node --test ui/test`).
        for job, body in jobs().items():
            if "npm " in body:
                self.assertIn("actions/setup-node@", body, job)
                self.assertIn("node-version: 26", body, job)

    def test_the_mac_store_build_puts_its_keychain_on_the_search_list(self):
        # codesign looks an identity up there, `--keychain` or not (macOS 26: "no identity found");
        # find-identity, which gets the path, finds it either way.
        text = (ROOT / "tool/build_mas.sh").read_text(encoding="utf-8")
        listed = text.find('security list-keychains -d user -s "$KC"')
        self.assertGreater(listed, text.find('security create-keychain -p "" "$KC"'))
        self.assertLess(listed, text.find('codesign --force --sign "$app_id"'))

    def test_no_environment_passed_whole_into_root_builds(self):
        self.assertNotIn("sudo -E", TEXT)


if __name__ == "__main__":
    unittest.main()
