import { createContext, useContext, useEffect, useSyncExternalStore, type ReactNode } from "react";
import { getApiErrorMessage } from "./api";
import { getCurrentUser, restoreSession } from "./auth";
import {
  DEV_BYPASS_AUTH,
  getAuthState,
  setAuthError,
  subscribeToAuthState,
  type AuthState,
} from "./auth-state";

const AuthContext = createContext<AuthState | null>(null);

export function AuthProvider({ children }: { children: ReactNode }) {
  const state = useSyncExternalStore(subscribeToAuthState, getAuthState, getAuthState);

  useEffect(() => {
    if (DEV_BYPASS_AUTH) return;

    let active = true;
    void restoreSession()
      .then(() => getCurrentUser())
      .catch((error: unknown) => {
        if (active && getAuthState().status === "authenticated") {
          setAuthError(getApiErrorMessage(error));
        }
      });

    return () => {
      active = false;
    };
  }, []);

  return <AuthContext.Provider value={state}>{children}</AuthContext.Provider>;
}

export function useAuth(): AuthState {
  const state = useContext(AuthContext);
  if (!state) throw new Error("useAuth harus digunakan di dalam AuthProvider.");
  return state;
}
