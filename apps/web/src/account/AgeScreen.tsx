import { Link } from "@tanstack/react-router";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { BornForm } from "./BornForm";
import type { Born } from "../room/generated/protocol";
import { BeforeYouTell } from "../safety/BeforeYouTell";

interface AgeScreenProps {
  /** The screen's heading, such as "Before you join". */
  title: string;
  /** Set when the server couldn't take the last answer. */
  problem?: boolean | undefined;
  /** What's kept of the answer, if not what a room keeps. */
  help?: string | undefined;
  onAnswer: (born: Born) => void;
  /** Anything more for the screen, after the question. */
  children?: ReactNode;
}

/**
 * Asks for a month and year of birth, before someone opens or joins a room (safety.md section 2).
 * Nothing on it hints at what age matters: no default, and the same words for everyone.
 */
export function AgeScreen({ title, problem, help, onAnswer, children }: AgeScreenProps) {
  const { t } = useTranslation();
  return (
    <div className="board">
      <h1 className="hf-title">{title}</h1>
      <BeforeYouTell />
      <BornForm help={help ?? t("room.age.help")} problem={problem} onAnswer={onAnswer} />
      {children}
    </div>
  );
}

/** What someone the instance's rules keep out sees. It doesn't say why. */
export function TurnedAway({ message }: { message: string }) {
  const { t } = useTranslation();
  return (
    <div className="board">
      <h1 className="hf-title">{t("room.title")}</h1>
      <p role="alert">{message}</p>
      <div className="board__buttons">
        <Link to="/" className="hf-button hf-button--secondary">
          {t("nav.home")}
        </Link>
      </div>
    </div>
  );
}
