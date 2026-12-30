#!/usr/bin/env python3
"""The mobile release workflow (docs/superpowers/specs/2026-12-29-store-release-tags-design.md): a
mobile-v tag publishes Android and iOS once both builds passed, a branch run sends nothing, and
store secrets never sit next to code that builds. Text checks, no YAML library."""

import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
TEXT = (ROOT / ".github/workflows/mobile-release.yml").read_text()
BUILDS = ["npm ", "cargo ", "rustup", "gradlew", "xcodegen", "check.sh", "build_apple"]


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


def with_word(job: str, word: str) -> list[str]:
    return [s for s in steps(job) if word in s]


class Mobile(unittest.TestCase):
    def test_runs_on_a_mobile_tag_or_a_chosen_repeat(self):
        self.assertIn('tags: ["mobile-v*"]', TEXT)
        self.assertIn("workflow_dispatch:", TEXT)
        self.assertIn("options: [all, android, ios]", TEXT)
        for job, platform in [("android", "android"), ("ios", "ios")]:
            c = condition(job)
            self.assertIn("github.event_name == 'push'", c, job)
            self.assertIn(f"inputs.repeat == '{platform}'", c, job)
            self.assertIn("inputs.repeat == 'all'", c, job)

    def test_builds_wait_for_the_guard_and_publish_waits_for_both(self):
        self.assertIn("    needs: guard\n", jobs()["android"])
        self.assertIn("    needs: guard\n", jobs()["ios"])
        self.assertIn("    needs: [android, ios]\n", jobs()["publish"])
        c = condition("publish")
        self.assertIn("!cancelled()", c)
        # Only success counts: an iOS build that never got a runner was neither failed nor
        # cancelled to `needs`, and publish ran (30 December 2026). A build this run did not choose
        # (the other app's repeat) is the only one that may be missing.
        for job in ("android", "ios"):
            self.assertIn(f"(needs.{job}.result == 'success' || (github.event_name != 'push' && inputs.repeat != '{job}' && inputs.repeat != 'all'))", c, job)
        self.assertNotIn("contains(needs", c)

    def test_guard_checks_the_tag_and_only_warns_on_a_branch(self):
        step = with_word("guard", "mobile_release.py check")[0]
        tag, branch = step.split("else", 1)
        self.assertIn('[ "$GITHUB_REF_TYPE" = tag ]', tag)
        # A pushed tag has no `repeat`: both apps are checked. A repeat checks the app it sends.
        self.assertIn('check "$GITHUB_REF_NAME" --only "${REPEAT:-all}"\n', tag)
        self.assertIn("REPEAT: ${{ inputs.repeat }}", step)
        self.assertIn("--warn", branch)
        self.assertNotIn("--warn", tag)

    def test_play_gets_production_completed_with_notes_and_mapping_on_a_tag_only(self):
        sends = with_word("publish", "play.py bundle")
        self.assertEqual(len(sends), 1)
        for flag in ("--track production", "--status completed", "--notes", "--mapping", "--commit"):
            self.assertIn(flag, sends[0], flag)
        self.assertIn("github.ref_type == 'tag'", step_if(sends[0]))
        self.assertIn("needs.android.result == 'success'", step_if(sends[0]))

    def test_app_store_finish_commits_on_a_tag_only(self):
        runs = with_word("publish", "finish --platform ios")
        self.assertEqual(len(runs), 2)
        for s in runs:
            self.assertIn("needs.ios.result == 'success'", step_if(s))
            if "--commit" in s:
                self.assertIn("github.ref_type == 'tag'", step_if(s))
            else:
                self.assertIn("github.ref_type != 'tag'", step_if(s))

    def test_ios_uploads_on_a_tag_only(self):
        up = with_word("ios", "asc_mac.py upload")
        self.assertEqual(len(up), 1)
        self.assertIn("--commit", up[0])
        self.assertIn("github.ref_type == 'tag'", step_if(up[0]))

    def test_store_secrets_never_sit_next_to_a_build(self):
        for job in jobs():
            for step in steps(job):
                if "secrets." in step:
                    for word in BUILDS:
                        self.assertNotIn(word, step, f"{job}: {word}")

    def test_xcodebuild_signs_with_the_app_store_key_and_nothing_else(self):
        signs = with_word("ios", "xcodebuild archive")
        self.assertEqual(len(signs), 1)
        self.assertEqual(set(re.findall(r"secrets\.(\w+)", signs[0])), {"ASC_KEY_ID", "ASC_ISSUER_ID"})

    def test_ios_signs_with_the_teams_certificates_in_a_throwaway_keychain(self):
        # Automatic signing with the App Store key alone mints a new development certificate on
        # every runner, whose private key dies with it; BIShare saw four in one afternoon. The
        # team's own Apple Distribution and Apple Development identities come in as p12 secrets
        # (30 December 2026), after the build that needs no secrets and before the archive.
        kc = with_word("ios", "security create-keychain")
        self.assertEqual(len(kc), 1)
        self.assertEqual(
            set(re.findall(r"secrets\.(\w+)", kc[0])),
            {"IOS_DIST_P12_BASE64", "IOS_DIST_P12_PASSWORD", "APPLE_DEV_P12_BASE64", "APPLE_DEV_P12_PASSWORD"},
        )
        self.assertIn('"Apple Distribution: .* (59T9LR42SG)"', kc[0])
        self.assertIn('"Apple Development: ', kc[0])
        self.assertIn('rm -f "$RUNNER_TEMP/dist.p12" "$RUNNER_TEMP/dev.p12"', kc[0])
        names = steps("ios")
        build = with_word("ios", "tool/build_apple.sh release")[0]
        archive = with_word("ios", "xcodebuild archive")[0]
        self.assertLess(names.index(build), names.index(kc[0]))
        self.assertLess(names.index(kc[0]), names.index(archive))
        gone = [s for s in names if step_if(s) == "always()" and "security delete-keychain" in s]
        self.assertEqual(len(gone), 1)

    def test_the_play_key_reaches_only_the_publish_job(self):
        for job in jobs():
            if job != "publish":
                self.assertNotIn("PLAY_SERVICE_ACCOUNT_JSON", jobs()[job], job)

    def test_a_tag_never_ships_a_debug_signed_bundle(self):
        key = with_word("android", "secrets.ANDROID_UPLOAD_JKS_BASE64")[0]
        self.assertIn('[ "$GITHUB_REF_TYPE" != tag ] || {', key)
        bundle = with_word("android", "bundleProdRelease")[0]
        self.assertIn("keytool -printcert -jarfile", bundle)
        self.assertIn('*"Android Debug"*', bundle)
        names = steps("android")
        self.assertLess(names.index(with_word("android", "tool/check.sh")[0]), names.index(key))
        self.assertLess(names.index(key), names.index(bundle))

    def test_signing_files_are_removed_whatever_happened(self):
        for job in ("android", "ios", "publish"):
            gone = [s for s in steps(job) if step_if(s) == "always()" and "rm -f" in s]
            self.assertTrue(gone, job)

    def test_store_jobs_use_the_store_environment(self):
        for job in ("android", "ios", "publish"):
            self.assertIn("    environment: store\n", jobs()[job], job)
        self.assertNotIn("environment:", jobs()["guard"])

    def test_ios_checks_leave_the_version_to_the_guard_only_when_told(self):
        # iOS waits for its own review while Android moves on (29 December 2026): on a branch the
        # iOS version may lag, and the guard has checked it on a tag.
        ios = (ROOT / "tool/check.sh").read_text().split("    ios)\n", 1)[1].split(";;", 1)[0]
        self.assertIn('[ -n "${CT_VERSION_CHECKED:-}" ] || python3 -I tool/check_ios_version.py', ios)
        step = with_word("ios", "tool/check.sh ios")[0]
        self.assertIn('CT_VERSION_CHECKED: "1"', step)
        self.assertIn("CT_VERSION_CHECKED", "".join(steps("guard")) + "".join(steps("ios")))

    def test_publish_outlasts_apples_processing(self):
        # The iOS build goes up at the end of its job, so publish waits for Apple's processing
        # (asc_mac.py wait_valid: up to 60 minutes) after Play.
        minutes = int(re.search(r"(?m)^    timeout-minutes: (\d+)$", jobs()["publish"]).group(1))
        self.assertGreaterEqual(minutes, 75)

    def test_a_stuck_ios_test_fails_and_leaves_its_log(self):
        # The first full iOS run on the runner sat in its tests for over 45 minutes with no output
        # (29 December 2026): each test gets a time limit, and the log comes back as an artifact.
        ios = (ROOT / "tool/check.sh").read_text().split("    ios)\n", 1)[1].split(";;", 1)[0]
        self.assertIn("-test-timeouts-enabled YES", ios)
        self.assertIn('log=${CT_IOS_LOG:-$(mktemp)}', ios)
        step = with_word("ios", "tool/check.sh ios")[0]
        self.assertIn("CT_IOS_TEST_TIMEOUT:", step)
        self.assertIn("CT_IOS_LOG:", step)
        logs = [s for s in steps("ios") if "upload-artifact" in s and "ios-test-log" in s]
        self.assertEqual(len(logs), 1)
        self.assertIn("if: failure()", logs[0])
        for job in ("android", "ios", "publish"):
            self.assertRegex(jobs()[job], r"(?m)^    timeout-minutes: \d+$", job)

    def test_a_slow_runner_gets_one_more_try_and_time(self):
        # While macOS runners were short (30 December 2026) one launch of the app took up to 83
        # seconds, a 30-second wait ran out and the data saver's test took 484 seconds: a failed
        # test runs once more (a real failure fails twice), and a test gets 15 minutes.
        ios = (ROOT / "tool/check.sh").read_text().split("    ios)\n", 1)[1].split(";;", 1)[0]
        self.assertIn('[ -z "${CT_IOS_RETRY:-}" ] || limit+=(-retry-tests-on-failure -test-iterations 2)', ios)
        step = with_word("ios", "tool/check.sh ios")[0]
        self.assertIn('CT_IOS_RETRY: "1"', step)
        self.assertGreaterEqual(int(re.search(r'CT_IOS_TEST_TIMEOUT: "(\d+)"', step).group(1)), 900)


if __name__ == "__main__":
    unittest.main()
