import {
  clearAuthentication,
  getAuthState,
  setAuthenticated,
  type AuthUser,
} from "./auth-state";

type ApiErrorPayload = {
  error?: {
    code?: string;
    message?: string;
    fields?: Record<string, string>;
  };
};

type ApiRequestOptions = Omit<RequestInit, "body"> & {
  body?: unknown;
  authenticated?: boolean;
  credentials?: RequestCredentials;
};

export class ApiError extends Error {
  readonly status: number;
  readonly code: string | null;
  readonly fields: Record<string, string>;

  constructor(
    message: string,
    status: number,
    code: string | null = null,
    fields: Record<string, string> = {},
  ) {
    super(message);
    this.name = "ApiError";
    this.status = status;
    this.code = code;
    this.fields = fields;
  }
}

export class ApiNetworkError extends Error {
  constructor() {
    super("Tidak dapat terhubung ke server. Periksa koneksi lalu coba lagi.");
    this.name = "ApiNetworkError";
  }
}

type AuthResponse = {
  accessToken: string;
  tokenType: "Bearer";
  expiresIn: number;
  user: AuthUser;
};

let refreshPromise: Promise<AuthResponse> | null = null;

function apiUrl(path: string): string {
  const baseUrl = import.meta.env.VITE_API_BASE_URL?.trim().replace(/\/+$/, "");
  if (!baseUrl) {
    throw new Error("VITE_API_BASE_URL belum dikonfigurasi.");
  }
  return `${baseUrl}${path.startsWith("/") ? path : `/${path}`}`;
}

async function parseResponse<T>(response: Response): Promise<T> {
  if (response.status === 204) return undefined as T;

  let payload: unknown;
  try {
    payload = await response.json();
  } catch {
    throw new ApiError(
      response.ok
        ? "Server mengirim respons yang tidak dapat dibaca."
        : "Permintaan gagal. Coba lagi.",
      response.status,
    );
  }

  if (!response.ok) {
    const error = (payload as ApiErrorPayload | null)?.error;
    throw new ApiError(
      error?.message ?? "Permintaan gagal. Coba lagi.",
      response.status,
      error?.code ?? null,
      error?.fields ?? {},
    );
  }

  return payload as T;
}

async function send(
  path: string,
  options: ApiRequestOptions,
  accessToken: string | null,
): Promise<Response> {
  const { body, authenticated, credentials, headers: requestHeaders, ...requestOptions } = options;
  const headers = new Headers(requestHeaders);
  headers.set("Accept", "application/json");

  let serializedBody: BodyInit | undefined;
  if (body !== undefined) {
    headers.set("Content-Type", "application/json");
    serializedBody = JSON.stringify(body);
  }
  if (authenticated && accessToken) {
    headers.set("Authorization", `Bearer ${accessToken}`);
  }

  try {
    return await fetch(apiUrl(path), {
      ...requestOptions,
      body: serializedBody,
      credentials: credentials ?? "omit",
      headers,
    });
  } catch (error) {
    if (error instanceof TypeError) throw new ApiNetworkError();
    throw error;
  }
}

export async function refreshAccessToken(): Promise<AuthResponse> {
  if (!refreshPromise) {
    refreshPromise = (async () => {
      try {
        const response = await send(
          "/api/v1/auth/refresh",
          { method: "POST", credentials: "include" },
          null,
        );
        const session = await parseResponse<AuthResponse>(response);
        setAuthenticated(session.accessToken, session.user);
        return session;
      } catch (error) {
        clearAuthentication(getApiErrorMessage(error));
        throw error;
      } finally {
        refreshPromise = null;
      }
    })();
  }
  return refreshPromise;
}

export async function apiRequest<T>(
  path: string,
  options: ApiRequestOptions = {},
  retriedAfterRefresh = false,
  accessToken = options.authenticated ? getAuthState().accessToken : null,
): Promise<T> {
  const response = await send(path, options, accessToken);
  if (response.status === 401 && options.authenticated) {
    if (retriedAfterRefresh) {
      clearAuthentication("Sesi berakhir. Silakan masuk kembali.");
      return parseResponse<T>(response);
    }

    const currentToken = getAuthState().accessToken;
    if (currentToken && accessToken !== currentToken) {
      return apiRequest<T>(path, options, true, currentToken);
    }

    const refreshedSession = await refreshAccessToken();
    return apiRequest<T>(path, options, true, refreshedSession.accessToken);
  }
  return parseResponse<T>(response);
}

export function getApiErrorMessage(error: unknown): string {
  if (error instanceof ApiError) {
    const fieldMessage = Object.values(error.fields)[0];
    return fieldMessage && !error.message.includes(fieldMessage)
      ? `${error.message} ${fieldMessage}`
      : error.message;
  }
  if (error instanceof Error) return error.message;
  return "Permintaan gagal. Coba lagi.";
}
