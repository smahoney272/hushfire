import { useTranslation } from "react-i18next";

const usual = ["they", "she", "he", "sheThey", "heThey", "any"] as const;

/** Suggestions for a pronouns field, which takes anything. Point the field's `list` at `id`. */
export function UsualPronouns({ id }: { id: string }) {
  const { t } = useTranslation();
  return (
    <datalist id={id}>
      {usual.map((which) => (
        <option key={which} value={t(`pronouns.${which}`)} />
      ))}
    </datalist>
  );
}
