import { apiRequest, refreshAccessToken } from "./api";
import {
  DEV_BYPASS_AUTH,
  DEV_MOCK_USER,
  clearAuthError,
  clearAuthentication,
  setAuthenticated,
  updateAuthenticatedUser,
  type AuthUser,
} from "./auth-state";

type RegisterInput = {
  fullName: string;
  email: string;
  password: string;
};

type RegisterResponse = {
  message: string;
  user: AuthUser;
};

type LoginResponse = {
  accessToken: string;
  tokenType: "Bearer";
  expiresIn: number;
  user: AuthUser;
};

type MeResponse = {
  user: AuthUser;
};

export async function register(input: RegisterInput): Promise<RegisterResponse> {
  const response = await apiRequest<RegisterResponse>("/api/v1/auth/register", {
    method: "POST",
    body: input,
    credentials: "include",
  });
  clearAuthError();
  return response;
}

export async function signIn(email: string, password: string): Promise<AuthUser> {
  if (DEV_BYPASS_AUTH) {
    setAuthenticated("dev-bypass-token", DEV_MOCK_USER);
    return DEV_MOCK_USER;
  }
  const session = await apiRequest<LoginResponse>("/api/v1/auth/login", {
    method: "POST",
    body: { email, password },
    credentials: "include",
  });
  setAuthenticated(session.accessToken, session.user);
  return session.user;
}

export async function getCurrentUser(): Promise<AuthUser> {
  if (DEV_BYPASS_AUTH) {
    updateAuthenticatedUser(DEV_MOCK_USER);
    return DEV_MOCK_USER;
  }
  const response = await apiRequest<MeResponse>("/api/v1/auth/me", {
    method: "GET",
    authenticated: true,
    credentials: "include",
  });
  updateAuthenticatedUser(response.user);
  return response.user;
}

export async function restoreSession(): Promise<AuthUser> {
  if (DEV_BYPASS_AUTH) {
    setAuthenticated("dev-bypass-token", DEV_MOCK_USER);
    return DEV_MOCK_USER;
  }
  const session = await refreshAccessToken();
  return session.user;
}

export async function signOut(): Promise<void> {
  if (DEV_BYPASS_AUTH) {
    clearAuthentication();
    return;
  }
  await apiRequest<void>("/api/v1/auth/logout", {
    method: "POST",
    authenticated: true,
    credentials: "include",
  });
  clearAuthentication();
}
