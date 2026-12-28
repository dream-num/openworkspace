import { accountCapabilities, PROFILE_BIO_MAX } from "@open-workspace/core/accounts";
import type { ProfileView, UpdateProfileInput } from "@open-workspace/core/accounts";
import type { User } from "@open-workspace/core/api";
import { useEffect, useState } from "react";
import { refreshSession } from "./account";
import { Avatar } from "./AccountMenu";
import { AppearanceSection } from "./AppearanceControl";
import { fetchSelfProfile } from "./avatar";
import type { ProfileState } from "./avatar";
import { callCapability } from "./capabilities";
import { useT } from "./i18n";
import { forgetCards } from "./people/directory";
import { ProfileAvatarControls } from "./ProfileAvatarControls";
import { refreshSelfIdentity } from "./self-identity";
import { errorText } from "./shell";
import { Button } from "./ui/Button";
import { Card } from "./ui/Card";
import { Lock } from "./ui/icons";
import { LoadingBar } from "./ui/LoadingBar";
import { TextField } from "./ui/TextField";
import { usePendingAction } from "./ui/usePendingAction";

function ProfileEditor({ user }: { user: User }) {
  const t = useT();
  const [profile, setProfile] = useState<ProfileState>();
  const [revision, setRevision] = useState(0);
  const [name, setName] = useState("");
  const [bio, setBio] = useState("");
  const [savingAvatar, setSavingAvatar] = useState(false);
  const [error, setError] = useState("");
  const [saved, setSaved] = useState(false);
  const actions = usePendingAction();

  useEffect(() => {
    let active = true;
    void fetchSelfProfile().then(
      (loaded) => {
        if (!active) return;
        setProfile(loaded);
        setName(loaded.name);
        setBio(loaded.bio ?? "");
      },
      () => {
        if (active) setError("workspace.profile.loadError");
      },
    );
    return () => {
      active = false;
    };
  }, [revision]);

  if (!profile)
    return error ? (
      <div role="alert">
        {t(error)}{" "}
        <Button
          onClick={() => {
            setError("");
            setRevision((value) => value + 1);
          }}
        >
          {t("workspace.tryAgain")}
        </Button>
      </div>
    ) : (
      <LoadingBar label={t("workspace.profile.loading")} />
    );

  const nameChanged = profile.canEditName && name.trim() !== profile.name;
  const bioChanged = bio.trim() !== (profile.bio ?? "");
  const canSave = (nameChanged || bioChanged) && (!nameChanged || Boolean(name.trim())) && !savingAvatar;

  async function save() {
    const changes: UpdateProfileInput = {};
    if (nameChanged) changes.name = name.trim();
    if (bioChanged) changes.bio = bio.trim();
    setError("");
    setSaved(false);
    try {
      const updated = await callCapability<ProfileView>(accountCapabilities.updateProfile.id, changes);
      setProfile((previous) => previous && { ...previous, ...updated, bio: updated.bio });
      setName(updated.name);
      setBio(updated.bio ?? "");
      forgetCards();
      refreshSelfIdentity();
      await refreshSession();
      setSaved(true);
    } catch (failure) {
      setError(errorText(failure));
    }
  }

  return (
    <form
      className="ac-profile"
      onSubmit={(event) => {
        event.preventDefault();
        if (canSave) void actions.run("save", save);
      }}
    >
      <div className="profile-avatar-row">
        <Avatar user={{ ...user, picture: profile.picture }} name={name.trim() || profile.name} size={72} />
        {profile.canEditAvatar ? (
          <ProfileAvatarControls
            picture={profile.picture}
            disabled={!!actions.pending}
            onBusyChange={(busy) => {
              setSavingAvatar(busy);
              setSaved(false);
            }}
            onChanged={(avatar) =>
              setProfile(
                (previous) =>
                  previous && { ...previous, picture: avatar.picture, avatarCustomized: avatar.avatarCustomized },
              )
            }
          />
        ) : (
          <span className="ac-managed">
            <Lock size={16} />
            {t("workspace.profile.managedByOrg")}
          </span>
        )}
      </div>
      <TextField
        label={t("workspace.profile.displayName")}
        autoComplete="name"
        maxLength={100}
        value={name}
        disabled={!profile.canEditName || !!actions.pending}
        hint={profile.canEditName ? undefined : t("workspace.profile.managedByOrg")}
        onChange={(event) => {
          setName(event.target.value);
          setSaved(false);
        }}
      />
      <TextField
        label={t("workspace.profile.bio")}
        placeholder={t("workspace.profile.bioPlaceholder")}
        maxLength={PROFILE_BIO_MAX}
        disabled={!!actions.pending}
        value={bio}
        onChange={(event) => {
          setBio(event.target.value);
          setSaved(false);
        }}
      />
      <div className="ac-profile-actions">
        {error && <span role="alert">{t(error)}</span>}
        {saved && (
          <span>
            <output>{t("workspace.profile.saved")}</output>
          </span>
        )}
        <Button type="submit" variant="filled" {...actions.button("save", !canSave)}>
          {t(actions.pending ? "workspace.profile.saving" : "workspace.profile.save")}
        </Button>
      </div>
    </form>
  );
}

export default function PersonalSettings({ user }: { user?: User }) {
  const t = useT();
  return (
    <main className="ac-page ac-personal">
      <h1>{t(user ? "workspace.profile.preferences" : "workspace.appearance.title")}</h1>
      {user && (
        <section className="ow-ui-card" aria-label={t("workspace.profile.edit")}>
          <h2>{t("workspace.profile.edit")}</h2>
          <ProfileEditor user={user} />
        </section>
      )}
      <Card>
        {user && <h2>{t("workspace.appearance.title")}</h2>}
        <AppearanceSection compact />
      </Card>
    </main>
  );
}
