import { Link } from "@tanstack/react-router";
import type { ReactNode, RefObject } from "react";
import { useTranslation } from "react-i18next";

/** A step of signing in: its title, and what it asks. */
export function SignInFrame({
  screen,
  title,
  children,
}: {
  screen: RefObject<HTMLDivElement | null>;
  title: string;
  children: ReactNode;
}) {
  return (
    <div className="board account" ref={screen}>
      <h1 className="hf-title">{title}</h1>
      {children}
    </div>
  );
}

/** The way back to the home screen. */
export function HomeLink() {
  const { t } = useTranslation();
  return (
    <div className="board__buttons">
      <Link to="/" className="hf-button hf-button--secondary">
        {t("nav.home")}
      </Link>
    </div>
  );
}
