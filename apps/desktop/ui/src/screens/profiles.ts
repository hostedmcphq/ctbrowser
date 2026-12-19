// Settings › Profiles (docs/superpowers/specs/2026-12-19-profiles-design.md; Android ProfilesScreen):
// every profile with its avatar and tab count, each opening its name, colour and Delete; then Add
// while there is room. Settings draws it only where profiles work (`profiles_list` supported).
import { call } from "../ipc.js";
import { plural, t } from "../i18n.js";
import { MAIN, avatar, freeColor, incognitoQuestion, profileForm, profileMenu, profileName, type ProfileInfo, type ProfileList } from "../profiles.js";
import { card, confirm, dialog, note, notify, redraw, row } from "./kit.js";

type Edit = { name: string; color: number } | "delete";

/** The form in a dialog: what to save, "delete", or null when cancelled. */
function ask(profile: ProfileInfo | null, color: number): Promise<Edit | null> {
  return dialog<Edit>((box, done) => {
    const remove = profile && profile.id !== MAIN ? () => done("delete") : undefined;
    box.append(profileForm({ profile, color, cancel: () => done(null), save: (name, picked) => done({ name, color: picked }), remove }));
    queueMicrotask(() => box.querySelector<HTMLInputElement>(".profile-name")?.select());
  });
}

/** Opens `id`, asking first when incognito tabs would close. False when the person said no. */
async function open(id: string): Promise<boolean> {
  if (await call<boolean>("profile_switch", { id, force: false })) return true;
  const yes = await dialog<boolean>((box, done) => {
    box.append(incognitoQuestion(() => done(true), () => done(false)));
    queueMicrotask(() => box.querySelector<HTMLElement>(".sheet-button.primary")?.focus());
  });
  return yes === true && (await call<boolean>("profile_switch", { id, force: true }));
}

/** Runs `change` and says so when it does not work. The screen follows `profiles-changed`. */
async function tried(change: () => Promise<void>): Promise<void> {
  try {
    await change();
  } catch {
    notify(t("could_not_change_profile"));
    redraw();
  }
}

async function edit(profile: ProfileInfo): Promise<void> {
  const answer = await ask(profile, profile.color);
  if (answer === null) return;
  if (answer !== "delete") return tried(async () => void (await call("profile_update", { id: profile.id, name: answer.name, color: answer.color })));
  const name = profileName(profile);
  if (!(await confirm(t("delete_x", name), t("delete_profile_explained"), t("delete")))) return;
  await tried(async () => {
    // The active profile's pages are open: Main opens first.
    const { active } = await call<ProfileList>("profiles_list");
    if (active === profile.id && !(await open(MAIN))) return;
    await call("profile_delete", { id: profile.id });
    notify(t("deleted_x", name));
  });
}

async function add(list: ProfileList): Promise<void> {
  const answer = await ask(null, freeColor(list.profiles));
  if (answer === null || answer === "delete") return;
  await tried(async () => {
    const made = await call<ProfileInfo>("profile_create", { name: answer.name, color: answer.color });
    await open(made.id);
  });
}

/** The group's content. */
export async function profilesSettings(): Promise<HTMLElement[]> {
  const list = await call<ProfileList>("profiles_list");
  const menu = profileMenu(list);
  return [
    note(t("profiles_explained")),
    card(
      ...list.profiles.map((p) => row({ lead: avatar(p), title: profileName(p), subtitle: plural("tabs_count", p.tabs), onClick: () => void edit(p) })),
      menu.canAdd ? row({ icon: "add", title: t("add_profile"), accent: true, onClick: () => void add(list) }) : null,
    ),
    ...(menu.canAdd ? [] : [note(t("profile_limit", list.max))]),
  ];
}
