import { useT } from "@open-workspace/client-core/i18n";
import { Card } from "@open-workspace/client-core/ui/Card";
import { OwnMessageStyle } from "./MessageStylePanel";

/** Personal settings › Account › Message style: the panel of Chat's own settings, for who looks for it here. */
export default function MessageStylePage() {
  const t = useT();
  return (
    <main className="ac-page ch-style-page">
      <h1>{t("chat.style.title")}</h1>
      <p className="ac-lead">{t("chat.style.help")}</p>
      <Card>
        <OwnMessageStyle />
      </Card>
    </main>
  );
}
