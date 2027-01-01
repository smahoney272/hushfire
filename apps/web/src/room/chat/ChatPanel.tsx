import { Button } from "@hushfire/ui";
import { useCallback, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import type { TableWords } from "../../board/words";
import type {
  Channel,
  ChatMessage,
  ChatRules,
  OpenChannel,
  WillPage,
  PersonId,
  SeatId,
  SideAsk,
  SideRooms as Side,
} from "../generated/protocol";
import { Refusing } from "../side/Refusing";
import { SideRooms } from "../side/SideRooms";
import { TalkPrivately } from "../side/TalkPrivately";
import { channelKey, messagesIn, type ChatState, type Saying } from "./chat";
import { Messages } from "./Messages";
import { isHidden, type Hiding } from "./hidden";
import type { Mentionable } from "./mentions";
import type { React } from "./Reactions";
import { Pages } from "./Pages";
import { ReadAloud } from "./ReadAloud";
import { RulesForChat } from "./RulesForChat";
import { Said, type MessageActions } from "./Said";
import { SwitchChannel } from "./SwitchChannel";
import { useChannelName } from "../../board/useChannelName";
import { useDrafts } from "./drafts";
import { useClaim } from "../../board/useClaim";
import type { useUnread } from "./useUnread";
import { Whispered } from "./Whispered";
import { WriteHere, type WhisperingTo } from "./WriteHere";
import "./chat.css";
import { useList } from "../../shared/formats";

/** What the chat asks of the room. */
export interface ChatAsks {
  say: (
    channel: Channel,
    words: string,
    claim: string | undefined,
    to: SeatId | undefined,
  ) => Promise<Saying>;
  unsay: (message: string) => void;
  react: React;
  edit: (message: string, words: string) => Promise<Saying>;
  keep: (page: WillPage, words: string) => Promise<Saying>;
  earlier: (channel: Channel, before: string) => void;
  mute: (person: PersonId, muted: boolean) => void;
  switchChannel: (channel: string, on: boolean) => void;
  setChatRules: (rules: ChatRules) => void;
  goSide: (ask: SideAsk) => void;
  talk: (seats: SeatId[], on: boolean) => void;
}

interface ChatPanelProps {
  /** The room and its game, which what's written and not sent is kept for. */
  about: string;
  /** The heading's, for the way straight there. */
  id: string;
  chat: ChatState;
  /** The side rooms, in a game that has them now. */
  side: Side | undefined;
  /** Whether this person runs the game. */
  narrator: boolean;
  /** Whether this person chooses the rules for the chat: the Narrator, or the host if the rules run it. */
  leads: boolean;
  /** Whether this person only watches, and never writes. */
  watches?: boolean;
  /** Whether the rules run the room's games, so nobody reads everything. */
  rules: boolean;
  words: TableWords;
  /** Everyone with a seat in the game, while it's being played. */
  seats: SeatId[];
  /** Which channel is open, and what's new in the rest. */
  reading: ReturnType<typeof useUnread>;
  /** Who a whisper is to, once they've chosen. */
  to: WhisperingTo | undefined;
  onTo: (to: WhisperingTo) => void;
  offline: boolean;
  /** Who can be mentioned. */
  people: Mentionable;
  asks: ChatAsks;
  onReport: (message: ChatMessage) => void;
  /** Whose words this person would rather not see. */
  hiding: Hiding;
}

const quietKey = "hushfire.chat.quiet.v1";

/** The words for who reads what's written in a channel. */
function readersOf(
  { channel, read_by, unnamed, overheard }: OpenChannel,
  narrator: boolean,
  rules: boolean,
) {
  if (read_by === "talk") return "chat.reads.talk";
  if (channel.line !== undefined) return narrator ? "chat.reads.player" : "chat.reads.narrator";
  if (read_by === "everyone") return "chat.reads.everyone";
  if (overheard) return read_by === "whisper" ? "chat.reads.whisperRead" : "chat.reads.sideRead";
  if (read_by === "side-room") return rules ? "chat.reads.sideRules" : "chat.reads.side";
  if (read_by === "whisper") return rules ? "chat.reads.whisperRules" : "chat.reads.whisper";
  if (rules) return unnamed ? "chat.reads.unnamedRules" : "chat.reads.membersRules";
  return unnamed ? "chat.reads.unnamed" : "chat.reads.members";
}

/** The words for why someone can't write in a channel. */
function whyNot(
  { silenced, muted, channels }: ChatState,
  { channel, on, read_by, overheard }: OpenChannel,
  narrator: boolean,
) {
  const talk = read_by === "talk";
  if (on === false && !talk) return "chat.cant.off";
  if (silenced) return "chat.cant.silenced";
  if (talk && on === false) return "chat.cant.talk";
  if (overheard && narrator) return "chat.cant.listening";
  const side = read_by === "side-room";
  if (side && narrator) return "chat.cant.sideNarrator";
  const whisper = read_by === "whisper";
  if (whisper && narrator) return "chat.cant.whisperNarrator";
  // A player is told of no mute but their own. The Narrator is told of all, and has none.
  const quiet = !narrator && muted.length > 0 && channel.line === undefined;
  if (quiet && !channels.some(({ channel: { line }, write }) => write && line === undefined))
    return "chat.cant.muted";
  if (side) return "chat.cant.side";
  if (whisper) return "chat.cant.whisper";
  return channel.id === undefined ? "chat.cant.playing" : "chat.cant.now";
}

/** The room's chat: the channels someone can read, what's written in the open one, and where to write. */
export function ChatPanel(props: ChatPanelProps) {
  const { id, chat, side, narrator, leads, rules, words, seats, reading, offline } = props;
  const { people, asks, onReport, watches, to, onTo, hiding } = props;
  const { t, i18n } = useTranslation();
  const nameOf = useChannelName(words, narrator);
  const inFull = useClaim(words.wording);
  const roleName = useCallback((role: string) => words.wording.name("role", role), [words]);
  const { open, choose, unread } = reading;
  // One for each channel, so what's meant for one never ends up in another.
  const [drafts, setDraft] = useDrafts(props.about);
  const [quiet, setQuiet] = useState(() => localStorage.getItem(quietKey) === "on");
  const time = useMemo(() => {
    const format = new Intl.DateTimeFormat(i18n.language, { timeStyle: "short" });
    return (seconds: number) => format.format(new Date(seconds * 1000));
  }, [i18n.language]);
  const { seatName } = words;
  const writer = useCallback(
    ({ from, yours, found }: ChatMessage) => {
      if (found) {
        // Only whoever runs the game is told who wrote it.
        const names = { name: seatName(found.seat), by: from?.name ?? "" };
        if (found.page === "will" || from === undefined || yours) {
          return t(`chat.found.${found.page}`, names);
        }
        return t(`chat.found.${found.page}By`, names);
      }
      if (yours) return t("chat.you");
      if (!from) return t("chat.unnamed");
      if (from.narrator) return t("chat.narrator", { name: from.name ?? "" });
      return from.name ?? t("chat.gone");
    },
    [t, seatName],
  );
  const actions: MessageActions = {
    unsay: asks.unsay,
    react: open?.write ? asks.react : undefined,
    edit: asks.edit,
    report: onReport,
    mute: narrator ? asks.mute : undefined,
    hide: hiding.hide,
  };
  const key = open ? channelKey(open.channel) : "";
  // What's meant for one side room mustn't end up in the next.
  const inside =
    open?.read_by === "side-room" ? side?.rooms.find(({ you }) => you === "inside") : undefined;
  const draftKey = inside ? `${key}-${inside.number}` : key;
  const shown = open ? messagesIn(chat, open.channel) : [];
  const seen = chat.whispering ?? [];
  const list = useList();
  /** Who was in a side room with them, wherever that's changed. */
  const companyOf = (message: ChatMessage) => {
    const names = (at: number) => list(shown[at]?.with ?? []);
    const at = shown.indexOf(message);
    const now = names(at);
    return now !== "" && now !== names(at - 1) ? now : undefined;
  };
  return (
    <section className="board__section chat" aria-labelledby={id}>
      <h2 id={id} className="hf-subheading" tabIndex={-1}>
        {t("chat.title")}
      </h2>
      {/* Read out when someone changes them, whatever else is going on. */}
      <div aria-live="polite">
        {chat.rules.slow === undefined ? null : (
          <p className="hf-small">{t("chat.slow", { count: chat.rules.slow })}</p>
        )}
        {chat.rules.filter && !chat.always_filtered ? (
          <p className="hf-small">{t("chat.filtered")}</p>
        ) : null}
      </div>
      {side ? (
        <SideRooms
          side={side}
          narrator={narrator}
          seatName={words.seatName}
          offline={offline}
          go={asks.goSide}
        />
      ) : null}
      {/* It's there before the first is seen, so that a screen reader reads that one too. */}
      {chat.channels.some(({ read_by }) => read_by === "whisper") || seen.length > 0 ? (
        <Whispered seen={seen} seatName={words.seatName} quiet={quiet} />
      ) : null}
      {narrator && seats.length > 0 ? (
        <TalkPrivately
          title={t("chat.talk.title")}
          send={t("chat.talk.start")}
          choices={seats}
          seatName={words.seatName}
          offline={offline}
          least={2}
          onSend={(chosen) => {
            const among = [...chosen].sort((a, b) => a - b);
            asks.talk(among, true);
            choose({ among });
          }}
        />
      ) : null}
      <div className="chat__channels" role="group" aria-label={t("chat.channels")}>
        {chat.channels.map(({ channel, on }) => {
          const count = unread(channel);
          return (
            <button
              key={channelKey(channel)}
              type="button"
              className="chat__channel"
              aria-pressed={channelKey(channel) === key}
              onClick={() => choose(channel)}
            >
              {nameOf(channel)} {on === false ? <em>{t("chat.switch.isOff")}</em> : null}{" "}
              {count > 0 ? <strong>{t("chat.new", { count })}</strong> : null}
            </button>
          );
        })}
      </div>
      {/* It's there before it says anything, so that a screen reader reads it out. */}
      <div aria-live="polite">
        {chat.channels.some(({ deaf }) => deaf) ? <p>{t("chat.deaf")}</p> : null}
      </div>
      {open ? (
        <>
          <Messages
            // Each channel keeps its own place.
            key={key}
            messages={shown}
            label={t("chat.messages", { channel: nameOf(open.channel) })}
            earlier={
              chat.more.some((channel) => channelKey(channel) === key)
                ? (before) => asks.earlier(open.channel, before)
                : undefined
            }
          >
            {(message) => (
              <Said
                key={message.id}
                message={message}
                writer={writer(message)}
                company={companyOf(message)}
                narrator={narrator}
                muted={message.from !== undefined && chat.muted.includes(message.from.person)}
                hidden={isHidden(hiding.hidden, message)}
                time={time}
                people={people}
                roleName={roleName}
                actions={actions}
              />
            )}
          </Messages>
          {open.write ? (
            <WriteHere
              key={`write-${draftKey}`}
              channel={nameOf(open.channel)}
              draft={drafts[draftKey] ?? ""}
              onDraft={(draft) => setDraft(draftKey, draft)}
              offline={offline}
              help={t(readersOf(open, narrator, rules))}
              people={people}
              roles={chat.claims}
              roleName={roleName}
              neighbours={open.neighbours?.seats.map((seat) => ({
                seat,
                name: words.seatName(seat),
              }))}
              whispering={to}
              onWhispering={onTo}
              send={(said, claim, to) => asks.say(open.channel, said, claim, to)}
            />
          ) : (
            <p className="board__muted">
              {t(watches ? "chat.cant.watching" : whyNot(chat, open, narrator))}
            </p>
          )}
          {open.neighbours && open.neighbours.seats.length > 0 ? (
            <Refusing
              title={t("chat.whisper.refuse.title")}
              help={t("chat.whisper.refuse.help")}
              others={open.neighbours.seats}
              refusing={open.neighbours.refusing}
              seatName={words.seatName}
              offline={offline}
              go={asks.goSide}
            />
          ) : null}
          {narrator && open.channel.among && seats.length > 0 ? (
            <Button onClick={() => asks.talk(open.channel.among ?? [], !open.on)}>
              {t(open.on ? "chat.talk.end" : "chat.talk.goOn")}
            </Button>
          ) : null}
          <SwitchChannel channel={open} name={nameOf(open.channel)} go={asks.switchChannel} />
        </>
      ) : null}
      {chat.pages && chat.pages.length > 0 ? (
        <Pages pages={chat.pages} offline={offline} keep={asks.keep} />
      ) : null}
      {leads ? (
        <RulesForChat
          // Someone else who runs the room may have changed them, so start again from what's so.
          key={`${chat.rules.slow}-${chat.rules.filter}`}
          rules={chat.rules}
          alwaysFiltered={chat.always_filtered}
          onSave={asks.setChatRules}
        />
      ) : null}
      <label className="chat__quiet">
        <input
          type="checkbox"
          checked={!quiet}
          onChange={(event) => {
            const on = !event.target.checked;
            if (on) localStorage.setItem(quietKey, "on");
            else localStorage.removeItem(quietKey);
            setQuiet(on);
          }}
        />
        {t("chat.readAloud")}
      </label>
      {quiet ? null : (
        <ReadAloud
          chat={chat}
          open={open?.channel}
          nameOf={nameOf}
          writer={writer}
          people={people}
          hidden={hiding.hidden}
          inFull={inFull}
        />
      )}
    </section>
  );
}
