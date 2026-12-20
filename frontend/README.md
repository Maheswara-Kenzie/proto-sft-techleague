
# Tech League frontend

Set the backend URL in `frontend/.env.local` before starting Vite:

```env
VITE_API_BASE_URL=http://127.0.0.1:8080
```

Use the same loopback host for the frontend and backend in the browser, for example `http://127.0.0.1:5173` with the URL above. The backend refresh cookie uses `SameSite=Lax`, so matching hosts keeps local refresh requests same-site. AXUM development CORS defaults allow both `localhost:5173` and `127.0.0.1:5173`.

Run `npm run dev` from this directory. `npm run build` runs the TypeScript build and creates the production bundle.
