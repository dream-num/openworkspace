import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { Switch } from "@open-workspace/client-core/ui/Switch";
import { useEffect, useState } from "react";

type Publisher = { id: string; name: string; enabled: boolean };

function PushPermissions({ conversation }: { conversation: string }) {
  const t = useT();
  const [accounts, setAccounts] = useState<Publisher[]>();
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState("");
  const [revision, setRevision] = useState(0);
  useEffect(() => {
    let current = true;
    async function read() {
      try {
        const list = await callCapability<{ accounts: Publisher[] }>("chat.push.list", { conversation });
        if (current) setAccounts(list.accounts);
      } catch (error) {
        if (current) setFailure(errorText(error));
      }
    }
    void read();
    return () => {
      current = false;
    };
  }, [conversation, revision]);

  async function change(account: string, enabled: boolean) {
    if (busy) return;
    setBusy(true);
    setFailure("");
    try {
      await callCapability("chat.push.set", { conversation, account, enabled });
      setAccounts((current) => current?.map((entry) => (entry.id === account ? { ...entry, enabled } : entry)));
    } catch (error) {
      setFailure(errorText(error));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="ch-push-permissions">
      {((!accounts && !failure) || busy) && <LoadingBar label={t("chat.push.loading")} />}
      {failure && (
        <div role="alert" className="ch-error">
          {failure}
          {!accounts && (
            <Button
              variant="text"
              onClick={() => {
                setFailure("");
                setRevision((value) => value + 1);
              }}
            >
              {t("chat.retry")}
            </Button>
          )}
        </div>
      )}
      {accounts?.length === 0 && <p>{t("chat.push.empty")}</p>}
      {accounts?.map((account) => (
        <Switch
          key={account.id}
          checked={account.enabled}
          disabled={busy}
          label={
            <>
              <bdi>{account.name}</bdi>
              <small>{account.id}</small>
            </>
          }
          onCheckedChange={(enabled) => void change(account.id, enabled)}
        />
      ))}
    </div>
  );
}

export function GroupPush({ conversation }: { conversation: string }) {
  const t = useT();
  const [open, setOpen] = useState(false);
  return (
    <details className="ch-push-settings" onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary>{t("chat.push.group")}</summary>
      <p>{t("chat.push.groupHelp")}</p>
      {open && <PushPermissions key={conversation} conversation={conversation} />}
    </details>
  );
}
