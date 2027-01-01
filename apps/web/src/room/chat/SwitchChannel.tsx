import { Button } from "@hushfire/ui";
import { useId } from "react";
import { useTranslation } from "react-i18next";
import type { OpenChannel } from "../generated/protocol";

interface SwitchChannelProps {
  channel: OpenChannel;
  name: string;
  go: (channel: string, on: boolean) => void;
}

/** Turning one of the game's channels on or off, for the Narrator (ADR 0090). */
export function SwitchChannel({ channel: { channel, on }, name, go }: SwitchChannelProps) {
  const { t } = useTranslation();
  const id = useId();
  if (on === undefined || channel.id === undefined) return null;
  const which = channel.id;
  return (
    <div className="chat__switch">
      <Button aria-describedby={id} onClick={() => go(which, !on)}>
        {t(on ? "chat.switch.off" : "chat.switch.on", { channel: name })}
      </Button>
      <p id={id} className="hf-small board__muted">
        {t(on ? "chat.switch.offHelp" : "chat.switch.onHelp")}
      </p>
    </div>
  );
}
