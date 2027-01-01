import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import { instance } from "../instance";
import { fetchAccount, signOut as endThisSession } from "./api";
import type { AccountView } from "./generated/protocol";

/** Who is using the app. */
export type AccountState =
  /** The instance has no accounts. */
  | { status: "off" }
  /** Still asking the server. */
  | { status: "loading" }
  /** Signed out. `deleting` when the account was just set to be deleted. */
  | { status: "signed-out"; deleting?: boolean }
  | { status: "signed-in"; account: AccountView };

interface AccountContext {
  state: AccountState;
  /** Shows a newly signed-in or changed account. */
  signedIn: (account: AccountView) => void;
  /** Forgets the account, after signing out or starting to delete it. */
  signedOut: (deleting?: boolean) => void;
  /** Asks the server again. */
  refresh: () => Promise<void>;
  /** Signs out of this session. */
  signOut: () => Promise<void>;
}

const Context = createContext<AccountContext | null>(null);

/** Keeps track of the signed-in account, if the instance has accounts. */
export function AccountProvider({ children }: { children: ReactNode }) {
  const on = instance.accounts.methods.length > 0;
  const [state, setState] = useState<AccountState>(on ? { status: "loading" } : { status: "off" });

  const refresh = useCallback(async () => {
    if (!on) return;
    const answer = await fetchAccount();
    setState(answer.ok ? { status: "signed-in", account: answer.value } : { status: "signed-out" });
  }, [on]);

  useEffect(() => {
    if (!on) return;
    let live = true;
    void fetchAccount().then((answer) => {
      if (!live) return;
      setState(
        answer.ok ? { status: "signed-in", account: answer.value } : { status: "signed-out" },
      );
    });
    return () => {
      live = false;
    };
  }, [on]);

  const signedIn = useCallback(
    (account: AccountView) => setState({ status: "signed-in", account }),
    [],
  );
  const signedOut = useCallback(
    (deleting = false) => setState({ status: "signed-out", deleting }),
    [],
  );

  const value = useMemo<AccountContext>(
    () => ({
      state,
      signedIn,
      signedOut,
      refresh,
      signOut: async () => {
        await endThisSession();
        setState({ status: "signed-out" });
      },
    }),
    [state, signedIn, signedOut, refresh],
  );
  return <Context.Provider value={value}>{children}</Context.Provider>;
}

/** The signed-in account and what can be done about it. */
export function useAccount(): AccountContext {
  const context = useContext(Context);
  if (!context) throw new Error("useAccount needs an AccountProvider");
  return context;
}
