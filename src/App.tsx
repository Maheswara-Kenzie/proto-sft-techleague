import { Component, lazy, Suspense, useEffect, useRef, useState, type ErrorInfo, type FormEvent, type ReactNode } from "react";
import {
  ArrowLeft,
  ArrowRight,
  ChartNoAxesColumn,
  ChevronDown,
  ClipboardCheck,
  Eye,
  EyeOff,
  LayoutGrid,
  Lock,
  LogOut,
  Mail,
  Menu,
  Moon,
  Package,
  ShoppingBag,
  Sparkles,
  Store,
  Sun,
  User,
  X,
} from "lucide-react";
import {
  BrowserRouter,
  Link,
  Navigate,
  NavLink,
  Route,
  Routes,
  useLocation,
  useNavigate,
} from "react-router-dom";
import { APP_NAME, APP_SUFFIX, authCopy } from "./data/copy";
import { categories } from "./data/categories";
import { register, signIn, signOut } from "./lib/auth";
import s from "./App.module.css";

const DashboardPage = lazy(() => import("./pages/BusinessPages").then((pages) => ({ default: pages.DashboardPage })));
const BusinessPerformancePage = lazy(() => import("./pages/BusinessPages").then((pages) => ({ default: pages.BusinessPerformancePage })));
const DecisionSimulatorPage = lazy(() => import("./pages/BusinessPages").then((pages) => ({ default: pages.DecisionSimulatorPage })));
const InventoryPage = lazy(() => import("./pages/BusinessPages").then((pages) => ({ default: pages.InventoryPage })));

function Theme({ className = "" }: { className?: string }) {
  const [dark, setDark] = useState(document.documentElement.dataset.theme === "dark");

  function toggleTheme() {
    const nextTheme = dark ? "light" : "dark";
    document.documentElement.dataset.theme = nextTheme;
    localStorage.setItem("theme", nextTheme);
    setDark(!dark);
  }

  return (
    <button
      type="button"
      className={`${s.theme} ${className}`}
      aria-label={dark ? "Gunakan tema terang" : "Gunakan tema gelap"}
      onClick={toggleTheme}
    >
      {dark ? <Sun size={20} aria-hidden="true" /> : <Moon size={20} aria-hidden="true" />}
    </button>
  );
}

function Logo() {
  return (
    <div className={s.logo}>
      <span className={s.logoIcon}><Store size={22} aria-hidden="true" /></span>
      <span>{APP_NAME} <b>{APP_SUFFIX}</b></span>
    </div>
  );
}

function SkeletonBlock({ className = "" }: { className?: string }) {
  return <span className={`${s.skeletonBlock} ${className}`} aria-hidden="true" />;
}

function SkeletonCard({ className = "", children }: { className?: string; children?: ReactNode }) {
  return <section className={`${s.skeletonCard} ${className}`} aria-hidden="true">{children}</section>;
}

function SkeletonRows({ count = 4 }: { count?: number }) {
  return (
    <div className={s.skeletonRows} aria-hidden="true">
      {Array.from({ length: count }, (_, index) => <SkeletonBlock key={index} />)}
    </div>
  );
}

function PageSkeleton({ path }: { path: string }) {
  const page = path.split("/")[1];

  return (
    <div className={s.pageSkeleton} role="status" aria-label="Memuat halaman">
      <span className={s.srOnly}>Memuat halaman...</span>
      <div className={s.skeletonHeading}>
        <SkeletonBlock className={s.skeletonTitle} />
        <SkeletonBlock className={s.skeletonDescription} />
      </div>
      {page === "dashboard" ? (
        <>
          <div className={s.skeletonMetrics}>
            {Array.from({ length: 4 }, (_, index) => <SkeletonCard key={index} className={s.skeletonMetric}><SkeletonRows count={2} /></SkeletonCard>)}
          </div>
          <div className={s.skeletonDashboard}>
            <SkeletonCard className={s.skeletonChart}><SkeletonRows count={5} /></SkeletonCard>
            <div className={s.skeletonStack}>
              <SkeletonCard><SkeletonRows count={3} /></SkeletonCard>
              <SkeletonCard><SkeletonRows count={3} /></SkeletonCard>
            </div>
          </div>
        </>
      ) : page === "performa-bisnis" ? (
        <SkeletonCard className={s.skeletonLarge}><SkeletonRows count={6} /></SkeletonCard>
      ) : page === "ai-agent-support" ? (
        <>
          <div className={s.skeletonTabs}>{Array.from({ length: 4 }, (_, index) => <SkeletonBlock key={index} />)}</div>
          <div className={s.skeletonTwoColumns}>
            <SkeletonCard className={s.skeletonLarge}><SkeletonRows count={5} /></SkeletonCard>
            <SkeletonCard className={s.skeletonLarge}><SkeletonRows count={4} /></SkeletonCard>
          </div>
        </>
      ) : page === "demand-inventory" ? (
        <>
          <div className={s.skeletonTabs}>{Array.from({ length: 3 }, (_, index) => <SkeletonBlock key={index} />)}</div>
          <SkeletonCard className={s.skeletonLarge}><SkeletonRows count={5} /></SkeletonCard>
        </>
      ) : (
        <SkeletonCard className={s.skeletonLarge}><SkeletonRows count={4} /></SkeletonCard>
      )}
    </div>
  );
}

function Brand() {
  const featureIcons = [<ClipboardCheck key="qc" />, <Package key="stok" />, <Sparkles key="asisten" />];
  return (
    <aside className={s.brand}>
      <h2>{authCopy.pitch}<br />tanpa <i className="serif">{authCopy.accent}</i></h2>
      <p>{authCopy.description}</p>
      <div className={s.features}>
        {authCopy.features.map(([title, description], index) => (
          <div className={s.feature} key={title}>
            <span>{featureIcons[index]}</span>
            <div><strong>{title}</strong><small>{description}</small></div>
          </div>
        ))}
      </div>
    </aside>
  );
}

type AuthField = {
  label: string;
  placeholder: string;
  icon: ReactNode;
  type?: "email" | "text" | "password";
  select?: boolean;
};

function Auth({ mode }: { mode: "login" | "register" }) {
  const navigate = useNavigate();
  const location = useLocation();
  const [showPassword, setShowPassword] = useState(false);
  const error = mode === "login" && new URLSearchParams(location.search).get("demo-error") === "1";
  const fields: AuthField[] = mode === "register"
    ? [
        { label: "Nama lengkap pemilik", placeholder: "Nama pemilik toko", icon: <User /> },
        { label: "Nama toko", placeholder: "Nama toko", icon: <Store /> },
        { label: "Kategori toko", placeholder: "Pilih kategori", icon: <LayoutGrid />, select: true },
        { label: "Alamat email", placeholder: "nama@contoh.id", icon: <Mail />, type: "email" },
        { label: "Kata sandi", placeholder: "Minimal 8 karakter", icon: <Lock />, type: "password" },
      ]
    : [
        { label: "Alamat email atau nama pengguna", placeholder: "nama@contoh.id", icon: <Mail /> },
        { label: "Kata sandi", placeholder: "Masukkan kata sandi", icon: <Lock />, type: "password" },
      ];

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (mode === "login") await signIn();
    else await register();
    navigate("/dashboard");
  }

  return (
    <div className={s.auth}>
      <Brand />
      <section className={s.authCard}>
        <header className={s.authHead}><Logo /><Theme /></header>
        <div className={mode === "login" ? s.loginForm : s.registerForm}>
          {mode === "register" && <Link to="/login" className={s.back}><ArrowLeft size={16} aria-hidden="true" />Kembali ke halaman masuk</Link>}
          <h1>{mode === "login" ? authCopy.login : authCopy.register}{" "}
            <i className="serif">{mode === "login" ? authCopy.loginAccent : authCopy.registerAccent}</i>
          </h1>
          {error && <div className={s.error} role="alert">{authCopy.error}</div>}
          <form onSubmit={submit}>
            {fields.map((field) => (
              <label className={s.field} key={field.label}>
                <b>{field.label}</b>
                <span className={`${s.input} ${error ? s.invalid : ""}`}>
                  {field.icon}
                  {field.select ? (
                    <>
                      <select defaultValue="" aria-label={field.label}>
                        <option value="" disabled>{field.placeholder}</option>
                        {categories.map((category) => <option key={category}>{category}</option>)}
                      </select>
                      <ChevronDown aria-hidden="true" />
                    </>
                  ) : (
                    <>
                      <input
                        required={false}
                        type={field.type === "password" ? (showPassword ? "text" : "password") : field.type ?? "text"}
                        placeholder={field.placeholder}
                      />
                      {field.type === "password" && (
                        <button
                          type="button"
                          aria-label={showPassword ? "Sembunyikan kata sandi" : "Tampilkan kata sandi"}
                          aria-pressed={showPassword}
                          onClick={() => setShowPassword(!showPassword)}
                        >
                          {showPassword ? <EyeOff aria-hidden="true" /> : <Eye aria-hidden="true" />}
                        </button>
                      )}
                    </>
                  )}
                </span>
              </label>
            ))}
            {mode === "login" && (
              <div className={s.options}>
                <label><input type="checkbox" /> Ingat saya</label>
                <Link to="/lupa-password">Lupa kata sandi?</Link>
              </div>
            )}
            <button type="submit" className={s.submit}>
              {mode === "login" ? "Masuk" : "Buat akun toko"}
              <i><ArrowRight aria-hidden="true" /></i>
            </button>
          </form>
          <div className={s.switch}>
            {mode === "login" ? <>Belum punya akun? <Link to="/register">Buat akun toko</Link></> : <>Sudah punya akun? <Link to="/login">Masuk</Link></>}
          </div>
        </div>
        <footer>{String.fromCharCode(169)} 2026 Software Kita Apa.namanya</footer>
      </section>
    </div>
  );
}

const navigation = [
  ["Dashboard", "/dashboard", Store],
  ["Performa Bisnis", "/performa-bisnis", ChartNoAxesColumn],
  ["AI Agent Support", "/ai-agent-support", Sparkles],
  ["Inspeksi QC", "/inspeksi-qc", ClipboardCheck],
  ["Demand & Inventory", "/demand-inventory", Package],
  ["Pesanan", "/pesanan", ShoppingBag],
] as const;

function AppShell({ children }: { children: ReactNode }) {
  const navigate = useNavigate();
  const location = useLocation();
  const [drawer, setDrawer] = useState(false);
  const [mobile, setMobile] = useState(false);
  const [collapsed, setCollapsed] = useState(false);
  const [readyPath, setReadyPath] = useState<string | null>(null);
  const pagePending = readyPath !== location.pathname;
  const menuButton = useRef<HTMLButtonElement>(null);
  const sidebar = useRef<HTMLElement>(null);

  useEffect(() => {
    const path = location.pathname;
    setReadyPath(null);
    const timer = window.setTimeout(() => setReadyPath(path), 450);
    return () => window.clearTimeout(timer);
  }, [location.pathname]);

  useEffect(() => {
    const media = window.matchMedia("(max-width: 900px)");
    const update = () => setMobile(media.matches);
    update();
    media.addEventListener("change", update);
    return () => media.removeEventListener("change", update);
  }, []);

  useEffect(() => {
    sidebar.current?.toggleAttribute("inert", mobile && !drawer);
  }, [drawer, mobile]);

  useEffect(() => {
    if (!drawer || !mobile) return;
    sidebar.current?.querySelector<HTMLElement>("a")?.focus();
    function closeOnEscape(event: KeyboardEvent) {
      if (event.key === "Escape") {
        setDrawer(false);
        menuButton.current?.focus();
      }
    }
    window.addEventListener("keydown", closeOnEscape);
    return () => window.removeEventListener("keydown", closeOnEscape);
  }, [drawer, mobile]);

  async function logOut() {
    await signOut();
    navigate("/login");
  }

  return (
    <div className={`${s.shell} ${collapsed ? s.collapsed : ""}`}>
      <button className={s.scrim} hidden={!drawer} onClick={() => setDrawer(false)} aria-label="Tutup menu navigasi" />
      <aside
        ref={sidebar}
        id="main-navigation"
        className={`${s.sidebar} ${drawer ? s.open : ""}`}
        aria-hidden={mobile && !drawer}
      >
        <div className={s.sidebarHeader}>
          <div className={s.sidebarLogo}><Logo /></div>
          <button
            type="button"
            className={s.sidebarToggle}
            aria-label={mobile ? "Tutup menu navigasi" : collapsed ? "Perluas menu navigasi" : "Ciutkan menu navigasi"}
            aria-controls="main-navigation"
            aria-expanded={mobile ? drawer : !collapsed}
            title={mobile ? "Tutup menu navigasi" : collapsed ? "Perluas menu navigasi" : "Ciutkan menu navigasi"}
            onClick={() => mobile ? setDrawer(false) : setCollapsed(!collapsed)}
          >
            {mobile ? <X size={20} aria-hidden="true" /> : <Menu size={20} aria-hidden="true" />}
          </button>
        </div>
        <small className={s.menuLabel}>NAVIGASI</small>
        <nav aria-label="Navigasi utama">
          {navigation.map(([label, path, Icon]) => (
            <NavLink
              end={path === "/dashboard"}
              to={path}
              key={path}
              aria-label={label}
              title={collapsed && !mobile ? label : undefined}
              onClick={() => setDrawer(false)}
              className={({ isActive }) => isActive ? s.active : s.navLink}
            >
              <Icon size={21} aria-hidden="true" /><span className={s.navText}>{label}</span>
            </NavLink>
          ))}
        </nav>
        <div className={s.user}>
          <b aria-hidden="true">M</b>
          <span><strong>Mey</strong><small>Pemilik toko</small></span>
          <button type="button" aria-label="Keluar" onClick={logOut}><LogOut aria-hidden="true" /></button>
        </div>
      </aside>
      <main className={s.main}>
        <div className={s.mobileHead}>
          <button
            ref={menuButton}
            type="button"
            aria-label="Buka menu"
            aria-controls="main-navigation"
            aria-expanded={drawer}
            onClick={() => setDrawer(true)}
          >
            <Menu aria-hidden="true" />
          </button>
          <Logo />
          <Theme />
        </div>
        {pagePending && <PageSkeleton path={location.pathname} />}
        <div
          className={pagePending ? s.hiddenContent : ""}
          aria-hidden={pagePending}
        >
          {!pagePending && children}
        </div>
        <Theme className={s.desktopTheme} />
      </main>
    </div>
  );
}

function Forgot() {
  return (
    <div className={s.auth}>
      <Brand />
      <section className={s.authCard}>
        <header className={s.authHead}><Logo /><Theme /></header>
        <div className={s.coming}>
          <span>SEGERA HADIR</span>
          <h1>Halaman lupa kata sandi</h1>
          <Link to="/login">Kembali ke halaman masuk</Link>
        </div>
      </section>
    </div>
  );
}

function ComingSoon() {
  return <AppShell><div className={s.coming}><span>SEGERA HADIR</span><h1>Halaman segera hadir</h1><Link to="/dashboard">Kembali ke Dashboard</Link></div></AppShell>;
}

function PageSuspense({ children }: { children: ReactNode }) {
  const location = useLocation();
  return <Suspense fallback={<PageSkeleton path={location.pathname} />}>{children}</Suspense>;
}

class PageBoundary extends Component<{ children: ReactNode }, { hasError: boolean }> {
  state = { hasError: false };

  static getDerivedStateFromError() {
    return { hasError: true };
  }

  componentDidCatch(error: Error, _info: ErrorInfo) {
    console.error("Halaman bisnis gagal dimuat.", error);
  }

  render() {
    if (this.state.hasError) {
      return (
        <div className={s.coming} role="alert">
          <h1>Halaman gagal dimuat</h1>
          <p>Periksa koneksi lalu muat ulang halaman.</p>
          <button type="button" className={s.submit} onClick={() => window.location.reload()}>Muat ulang</button>
          <p><Link to="/dashboard">Kembali ke Dashboard</Link></p>
        </div>
      );
    }
    return this.props.children;
  }
}

function NotFound() {
  return <main className={s.coming}><h1>Halaman tidak ditemukan</h1><Link to="/dashboard">Ke Dashboard</Link></main>;
}

export default function App() {
  return (
    <BrowserRouter future={{ v7_startTransition: true, v7_relativeSplatPath: true }}>
      <Routes>
        <Route path="/" element={<Navigate to="/login" replace />} />
        <Route path="/login" element={<Auth mode="login" />} />
        <Route path="/register" element={<Auth mode="register" />} />
        <Route path="/lupa-password" element={<Forgot />} />
        <Route path="/dashboard" element={<AppShell><PageBoundary><PageSuspense><DashboardPage /></PageSuspense></PageBoundary></AppShell>} />
        <Route path="/performa-bisnis" element={<AppShell><PageBoundary><PageSuspense><BusinessPerformancePage /></PageSuspense></PageBoundary></AppShell>} />
        <Route path="/ai-agent-support" element={<AppShell><PageBoundary><PageSuspense><DecisionSimulatorPage /></PageSuspense></PageBoundary></AppShell>} />
        <Route path="/inspeksi-qc" element={<ComingSoon />} />
        <Route path="/demand-inventory" element={<AppShell><PageBoundary><PageSuspense><InventoryPage /></PageSuspense></PageBoundary></AppShell>} />
        <Route path="/pesanan" element={<ComingSoon />} />
        <Route path="/inventori" element={<Navigate to="/demand-inventory" replace />} />
        <Route path="/asisten-ai" element={<Navigate to="/ai-agent-support" replace />} />
        <Route path="/produk" element={<ComingSoon />} />
        <Route path="/sop-qc" element={<ComingSoon />} />
        <Route path="*" element={<NotFound />} />
      </Routes>
    </BrowserRouter>
  );
}
