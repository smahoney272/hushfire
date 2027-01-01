import { Button, useAnnounce } from "@hushfire/ui";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { saveJson } from "../shared/save";
import { useAccount } from "./AccountProvider";
import { fetchData } from "./api";
import { problemOf, type Problem } from "./problem";
import { ProblemText } from "./ProblemText";

/** Downloads everything kept about the account, as a JSON file. */
export function DownloadData() {
  const { t } = useTranslation();
  const announce = useAnnounce();
  const { signedOut } = useAccount();
  const [problem, setProblem] = useState<Problem | null>(null);
  const [busy, setBusy] = useState(false);
  const id = useId();

  const download = async () => {
    setBusy(true);
    const answer = await fetchData();
    setBusy(false);
    if (!answer.ok) {
      if (answer.reason === "signed-out") signedOut();
      setProblem(problemOf(answer));
      return;
    }
    setProblem(null);
    const today = new Date().toISOString().slice(0, 10);
    saveJson(answer.value, t("account.data.file", { date: today }));
    announce(t("account.data.done"));
  };

  return (
    <>
      <ProblemText id={`${id}-problem`} problem={problem} />
      <div className="board__buttons">
        <Button disabled={busy} onClick={() => void download()}>
          {t("account.data.go")}
        </Button>
      </div>
    </>
  );
}
