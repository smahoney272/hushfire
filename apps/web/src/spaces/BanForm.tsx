import { useState } from "react";
import { useTranslation } from "react-i18next";
import { banFrom } from "../moderation/api";
import type { Category } from "../moderation/generated/protocol";
import { ReasonForm } from "../moderation/ReasonForm";
import { inDays, LengthChoice, RuleChoice, type Length } from "../moderation/RuleAndLength";
import { useWords } from "../moderation/words";

interface BanFormProps {
  /** Where the server has the place. */
  at: string;
  member: string;
  name: string;
  onBanned: () => Promise<void>;
}

/** Bans a member from a space or a group. They're told the rule and the reason. */
export function BanForm(props: BanFormProps) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  return (
    <details className="spaces__manage" onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary>{t("spaces.bans.ban", { name: props.name })}</summary>
      {/* There's one for every member, so none is made until it's wanted. */}
      {open ? <Form {...props} /> : null}
    </details>
  );
}

function Form({ at, member, name, onBanned }: BanFormProps) {
  const { t } = useTranslation();
  const words = useWords();
  const [length, setLength] = useState<Length>("7");
  const [rule, setRule] = useState<Category>("abuse");
  return (
    <>
      <p>{t("moderation.does.banHere")}</p>
      <ReasonForm
        label={t("moderation.act.reason")}
        help={t("spaces.bans.told")}
        go={t("spaces.bans.go", { name })}
        usual={words("ban", rule)}
        before={
          <>
            <LengthChoice value={length} onChange={setLength} />
            <RuleChoice value={rule} onChange={setRule} />
          </>
        }
        send={async (reason) => {
          const answer = await banFrom(at, { member, rule, reason, ...inDays(length) });
          if (!answer.ok) return answer.reason;
          await onBanned();
          return undefined;
        }}
      />
    </>
  );
}
