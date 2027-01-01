import type { ButtonHTMLAttributes, ReactNode } from "react";

type Base = Omit<ButtonHTMLAttributes<HTMLButtonElement>, "className"> & {
  children: ReactNode;
  className?: string;
};

/**
 * Props for {@link Button}. A danger button must carry an icon as well as words, so it never
 * relies on colour.
 */
export type ButtonProps = Base &
  (
    { variant?: "primary" | "secondary"; icon?: ReactNode } | { variant: "danger"; icon: ReactNode }
  );

/**
 * A round pill button in sentence case. Use one primary per view. Labels say what happens
 * ("Pull up a chair", not "Submit").
 */
export function Button({
  variant = "secondary",
  icon,
  children,
  className,
  type = "button",
  ...props
}: ButtonProps) {
  const classes = ["hf-button", `hf-button--${variant}`, className].filter(Boolean).join(" ");
  return (
    <button type={type} className={classes} {...props}>
      {icon ? (
        <span className="hf-button__icon" aria-hidden="true">
          {icon}
        </span>
      ) : null}
      {children}
    </button>
  );
}
