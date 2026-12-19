import { useEffect, useRef, useState, type FormEvent } from "react";
import {
  ArrowUp,
  ChevronRight,
  FileText,
  Maximize2,
  MessageSquare,
  Minimize2,
  Search,
  Sparkles,
  SquarePen,
  X,
} from "lucide-react";
import { dashboardTotals, inventoryItems, products } from "../data/mockBusinessData";
import styles from "./AssistantWidget.module.css";

type MessageRole = "assistant" | "user";
type ConversationDay = "today" | "yesterday";
type AssistantMode = "chat" | "new" | "history";

interface ChatMessage {
  id: string;
  role: MessageRole;
  text: string;
  time: string;
}

interface ChatConversation {
  id: string;
  title: string;
  day: ConversationDay;
  time: string;
  messages: ChatMessage[];
}

const currency = (value: number) =>
  new Intl.NumberFormat("id-ID", {
    style: "currency",
    currency: "IDR",
    maximumFractionDigits: 0,
  }).format(value);

function message(id: string, role: MessageRole, text: string, time: string): ChatMessage {
  return { id, role, text, time };
}

function outcomeReply() {
  const outcome = dashboardTotals.fixedExpense + dashboardTotals.variableExpense;
  return `Di data contoh Juni 2026, outcome berjumlah ${currency(outcome)}. Pengeluaran tetap ${currency(dashboardTotals.fixedExpense)} dan pengeluaran tidak tetap ${currency(dashboardTotals.variableExpense)}. Pengeluaran tidak tetap menjadi bagian terbesar, jadi periksa transaksi variabel untuk menemukan pos yang paling berpengaruh.`;
}

const initialConversations: ChatConversation[] = [
  {
    id: "today-analysis",
    title: "Analisis Layanan Toko",
    day: "today",
    time: "11:09",
    messages: [
      message("analysis-1", "assistant", "Halo 👋\nAda yang bisa saya bantu hari ini?", "11:08"),
      message("analysis-2", "user", "Tolong ringkas kondisi toko bulan ini.", "11:09"),
      message(
        "analysis-3",
        "assistant",
        `Di data contoh Juni 2026, pemasukan ${currency(dashboardTotals.income)} dan outcome ${currency(dashboardTotals.fixedExpense + dashboardTotals.variableExpense)}. Laba bersih tercatat ${currency(dashboardTotals.netProfit)} dengan margin ${new Intl.NumberFormat("id-ID").format(dashboardTotals.profitMargin)}%.`,
        "11:09",
      ),
    ],
  },
  {
    id: "today-outcome",
    title: "Kenapa outcome bulan ini tinggi?",
    day: "today",
    time: "09:40",
    messages: [
      message("outcome-1", "assistant", "Halo 👋\nAda yang bisa saya bantu hari ini?", "09:39"),
      message("outcome-2", "user", "Kenapa outcome bulan ini tinggi?", "09:40"),
      message("outcome-3", "assistant", outcomeReply(), "09:40"),
      message("outcome-4", "user", "Bisa rincikan pengeluaran tetap dan tidak tetap?", "09:41"),
      message(
        "outcome-5",
        "assistant",
        `Tetap ${currency(dashboardTotals.fixedExpense)} dan tidak tetap ${currency(dashboardTotals.variableExpense)}. Periksa transaksi keluar untuk melihat rincian tiap pembelian.`,
        "09:41",
      ),
    ],
  },
  {
    id: "yesterday-restock",
    title: "Rekomendasi restock Tas Kanvas",
    day: "yesterday",
    time: "16:15",
    messages: [
      message("restock-1", "assistant", "Halo 👋\nAda yang bisa saya bantu hari ini?", "16:14"),
      message("restock-2", "user", "Apakah Tas Kanvas perlu di-restock?", "16:15"),
      message(
        "restock-3",
        "assistant",
        inventoryItems.find((item) => item.id === "TSK-014")?.recommendation ?? "Periksa stok sebelum membuat pesanan ulang.",
        "16:15",
      ),
      message("restock-4", "user", "Baik, saya cek pemasok dulu.", "16:16"),
    ],
  },
  {
    id: "yesterday-profit",
    title: "Ringkasan laba minggu lalu",
    day: "yesterday",
    time: "14:02",
    messages: [
      message("profit-1", "assistant", "Halo 👋\nAda yang bisa saya bantu hari ini?", "14:01"),
      message("profit-2", "user", "Tolong ringkas laba minggu lalu.", "14:02"),
      message("profit-3", "assistant", "Data contoh yang tersedia hanya mencakup Juni 2026, jadi ringkasan minggu lalu belum tersedia.", "14:02"),
      message("profit-4", "user", "Bagaimana kondisi laba bulan ini?", "14:03"),
      message("profit-5", "assistant", `Laba bersih bulan ini ${currency(dashboardTotals.netProfit)} dengan margin ${new Intl.NumberFormat("id-ID").format(dashboardTotals.profitMargin)}%.`, "14:03"),
      message("profit-6", "user", "Terima kasih.", "14:03"),
    ],
  },
];

const suggestions = [
  "Kenapa outcome bulan ini tinggi?",
  "Produk mana yang paling laris?",
  "Cek stok yang hampir habis",
];

function currentTime() {
  return new Intl.DateTimeFormat("id-ID", { hour: "2-digit", minute: "2-digit" }).format(new Date());
}

function getDemoReply(prompt: string) {
  const query = prompt.toLocaleLowerCase("id-ID");

  if (query.includes("minggu lalu")) {
    return "Data contoh yang tersedia hanya mencakup Juni 2026, jadi ringkasan minggu lalu belum tersedia.";
  }

  if (query.includes("outcome") || query.includes("pengeluaran") || query.includes("biaya")) {
    return outcomeReply();
  }

  if (query.includes("produk") || query.includes("laris")) {
    const bestSeller = [...products].sort((a, b) => b.unitsSold - a.unitsSold)[0];
    return `${bestSeller.name} menjadi produk dengan penjualan tertinggi pada data contoh, sebanyak ${bestSeller.unitsSold} unit.`;
  }

  if (query.includes("stok") || query.includes("restock") || query.includes("habis")) {
    const lowStock = inventoryItems.filter((item) => item.group === "menipis");
    const itemSummary = lowStock.map((item) => `${item.name} (${item.stock} unit)`).join(", ");
    return `Dari data contoh, stok yang perlu diperiksa: ${itemSummary}. Pastikan jumlah dan pemasok sebelum membuat pesanan ulang.`;
  }

  if (query.includes("laba") || query.includes("margin")) {
    return `Pada data contoh Juni 2026, laba bersih ${currency(dashboardTotals.netProfit)} dengan margin ${new Intl.NumberFormat("id-ID").format(dashboardTotals.profitMargin)}%.`;
  }

  return "Balasan demo memakai data contoh Dashboard. Untuk pertanyaan lain, layanan AI belum terhubung.";
}

function AssistantIdentity({ titleId }: { titleId: string }) {
  return (
    <div className={styles.identity}>
      <span className={styles.avatar}><Sparkles size={19} aria-hidden="true" /></span>
      <span className={styles.identityCopy}>
        <strong id={titleId}>Asisten AI Anda</strong>
        <span className={styles.status} aria-label="Online, mode demo lokal">
          <i aria-hidden="true" />Online
        </span>
      </span>
    </div>
  );
}

function ChatHeader({
  mode,
  onNewChat,
  onShowHistory,
  onExpand,
  onMinimize,
  onClose,
  fullscreen = false,
}: {
  mode: AssistantMode;
  onNewChat: () => void;
  onShowHistory: () => void;
  onExpand: () => void;
  onMinimize: () => void;
  onClose: () => void;
  fullscreen?: boolean;
}) {
  const titleId = fullscreen ? "assistant-title-full" : "assistant-title-compact";

  return (
    <header className={styles.widgetHeader}>
      <AssistantIdentity titleId={titleId} />
      <div className={styles.headerActions}>
        {fullscreen ? (
          <>
            <button type="button" className={styles.headerAction} aria-label="Kembali ke widget" title="Kembali ke widget" onClick={onMinimize}>
              <Minimize2 size={16} aria-hidden="true" />
            </button>
            <button type="button" className={styles.headerAction} aria-label="Tutup Asisten AI" title="Tutup" onClick={onClose}>
              <X size={17} aria-hidden="true" />
            </button>
          </>
        ) : (
          <>
            <button
              type="button"
              className={`${styles.headerAction} ${mode === "new" ? styles.headerActionActive : ""}`}
              aria-label="Chat baru"
              title="Chat baru"
              aria-pressed={mode === "new"}
              onClick={onNewChat}
            >
              <SquarePen size={15} aria-hidden="true" />
            </button>
            <button
              type="button"
              className={`${styles.headerAction} ${mode === "history" ? styles.headerActionActive : ""}`}
              aria-label="Riwayat percakapan"
              title="Riwayat percakapan"
              aria-pressed={mode === "history"}
              onClick={onShowHistory}
            >
              <FileText size={15} aria-hidden="true" />
            </button>
            <button type="button" className={styles.headerAction} aria-label="Layar penuh" title="Layar penuh" onClick={onExpand}>
              <Maximize2 size={15} aria-hidden="true" />
            </button>
            <button type="button" className={styles.headerAction} aria-label="Tutup Asisten AI" title="Tutup" onClick={onClose}>
              <X size={17} aria-hidden="true" />
            </button>
          </>
        )}
      </div>
    </header>
  );
}

function HistoryPanel({
  conversations,
  activeId,
  search,
  onSearchChange,
  onSelect,
  onNewChat,
  fullscreen = false,
}: {
  conversations: ChatConversation[];
  activeId: string | null;
  search: string;
  onSearchChange: (value: string) => void;
  onSelect: (id: string) => void;
  onNewChat: () => void;
  fullscreen?: boolean;
}) {
  const filtered = conversations.filter((conversation) =>
    conversation.title.toLocaleLowerCase("id-ID").includes(search.trim().toLocaleLowerCase("id-ID")),
  );
  const groups: Array<[ConversationDay, string]> = [
    ["today", "HARI INI"],
    ["yesterday", "KEMARIN"],
  ];

  return (
    <aside className={`${styles.historyPanel} ${fullscreen ? styles.fullscreenHistory : styles.compactHistory}`} aria-label="Riwayat percakapan">
      {fullscreen ? (
        <button type="button" className={styles.newChatButton} onClick={onNewChat}>+ Chat Baru</button>
      ) : (
        <h2>Riwayat Percakapan</h2>
      )}
      <label className={styles.searchBox}>
        <Search size={16} aria-hidden="true" />
        <span className={styles.visuallyHidden}>Cari percakapan</span>
        <input
          type="search"
          value={search}
          onChange={(event) => onSearchChange(event.target.value)}
          placeholder={fullscreen ? "Cari riwayat..." : "Cari percakapan..."}
        />
      </label>
      <div className={styles.historyList}>
        {groups.map(([day, label]) => {
          const items = filtered.filter((conversation) => conversation.day === day);
          if (items.length === 0) return null;

          return (
            <section className={styles.historyGroup} key={day} aria-label={label}>
              <h3>{label}</h3>
              {items.map((conversation) => (
                <button
                  type="button"
                  key={conversation.id}
                  className={`${styles.historyItem} ${activeId === conversation.id ? styles.historyItemActive : ""}`}
                  aria-current={activeId === conversation.id ? "true" : undefined}
                  onClick={() => onSelect(conversation.id)}
                >
                  <span className={styles.historyItemCopy}>
                    <strong>{conversation.title}</strong>
                    <small>{conversation.time} · {conversation.messages.length} pesan</small>
                  </span>
                  <ChevronRight size={16} aria-hidden="true" />
                </button>
              ))}
            </section>
          );
        })}
        {filtered.length === 0 && (
          <p className={styles.historyEmpty}>Tidak ada percakapan yang cocok. Coba kata lain.</p>
        )}
      </div>
      {!fullscreen && (
        <button type="button" className={styles.historyNewButton} onClick={onNewChat}>+ Mulai Chat Baru</button>
      )}
    </aside>
  );
}

function MessageList({ conversation }: { conversation: ChatConversation | undefined }) {
  const listRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const list = listRef.current;
    if (list) list.scrollTop = list.scrollHeight;
  }, [conversation?.id, conversation?.messages.length]);

  if (!conversation) {
    return <p className={styles.historyEmpty}>Mulai chat baru untuk mengirim pesan.</p>;
  }

  return (
    <div className={styles.messageList} ref={listRef} role="log" aria-label={`Percakapan ${conversation.title}`} aria-live="polite">
      {conversation.messages.map((item) => (
        <div className={`${styles.messageRow} ${item.role === "user" ? styles.userMessage : styles.assistantMessage}`} key={item.id}>
          <p className={styles.messageBubble}>{item.text}</p>
          <time className={styles.messageTime}>{item.time}</time>
        </div>
      ))}
    </div>
  );
}

function ChatComposer({
  draft,
  onDraftChange,
  onSend,
}: {
  draft: string;
  onDraftChange: (value: string) => void;
  onSend: (value: string) => void;
}) {
  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    onSend(draft);
  }

  return (
    <form className={styles.composer} onSubmit={submit}>
      <label className={styles.visuallyHidden} htmlFor="assistant-message">Tulis pesanmu</label>
      <input
        id="assistant-message"
        value={draft}
        onChange={(event) => onDraftChange(event.target.value)}
        placeholder="Tulis pesanmu..."
        autoComplete="off"
      />
      <button type="submit" aria-label="Kirim pesan" disabled={!draft.trim()}>
        <ArrowUp size={19} aria-hidden="true" />
      </button>
    </form>
  );
}

function ConversationContent({
  mode,
  conversation,
  draft,
  onDraftChange,
  onSend,
  fullscreen = false,
}: {
  mode: "chat" | "new";
  conversation: ChatConversation | undefined;
  draft: string;
  onDraftChange: (value: string) => void;
  onSend: (value: string) => void;
  fullscreen?: boolean;
}) {
  return (
    <section className={`${styles.conversationContent} ${fullscreen ? styles.fullscreenConversation : ""}`} aria-label="Percakapan Asisten AI">
      <div className={styles.conversationBody}>
        {mode === "new" ? (
          <div className={styles.newChatState}>
            <span className={styles.newChatIcon}><Sparkles size={24} aria-hidden="true" /></span>
            <h2>Mulai percakapan baru</h2>
            <p>Tanyakan analisis penjualan, stok, atau pengeluaran tokomu.</p>
            <div className={styles.suggestionList}>
              {suggestions.map((suggestion) => (
                <button type="button" className={styles.suggestionChip} key={suggestion} onClick={() => onSend(suggestion)}>
                  {suggestion}
                </button>
              ))}
            </div>
          </div>
        ) : (
          <MessageList conversation={conversation} />
        )}
      </div>
      <footer className={styles.chatFooter}>
        {mode === "chat" && (
          <button type="button" className={styles.suggestionChip} onClick={() => onSend(suggestions[0])}>
            {suggestions[0]}
          </button>
        )}
        <ChatComposer draft={draft} onDraftChange={onDraftChange} onSend={onSend} />
        <p className={styles.disclaimer}>
          <span>Balasan demo memakai data contoh Dashboard, belum terhubung ke layanan AI.</span>
          <span>AI dapat membuat kesalahan. Pastikan untuk memverifikasi informasi penting.</span>
        </p>
      </footer>
    </section>
  );
}

export default function AssistantWidget() {
  const [isOpen, setIsOpen] = useState(false);
  const [isFullscreen, setIsFullscreen] = useState(false);
  const [mode, setMode] = useState<AssistantMode>("chat");
  const [conversations, setConversations] = useState(initialConversations);
  const [activeId, setActiveId] = useState<string | null>("today-analysis");
  const [search, setSearch] = useState("");
  const [draft, setDraft] = useState("");
  const launcherRef = useRef<HTMLButtonElement>(null);
  const newConversationCount = useRef(0);
  const activeConversation = conversations.find((conversation) => conversation.id === activeId);

  function closeAssistant() {
    setIsOpen(false);
    setIsFullscreen(false);
    window.requestAnimationFrame(() => launcherRef.current?.focus());
  }

  useEffect(() => {
    if (!isOpen) return;
    function closeOnEscape(event: KeyboardEvent) {
      if (event.key === "Escape") closeAssistant();
    }
    window.addEventListener("keydown", closeOnEscape);
    return () => window.removeEventListener("keydown", closeOnEscape);
  }, [isOpen]);

  function startNewChat() {
    setActiveId(null);
    setMode("new");
    setSearch("");
    setDraft("");
  }

  function selectConversation(id: string) {
    setActiveId(id);
    setMode("chat");
  }

  function sendMessage(rawText: string) {
    const text = rawText.trim();
    if (!text) return;

    const time = currentTime();
    const userMessage = message(`user-${Date.now()}`, "user", text, time);
    const assistantMessage = message(`assistant-${Date.now() + 1}`, "assistant", getDemoReply(text), time);

    if (activeId) {
      setConversations((current) => {
        const existing = current.find((conversation) => conversation.id === activeId);
        if (!existing) return current;
        const updated = {
          ...existing,
          day: "today" as const,
          time,
          messages: [...existing.messages, userMessage, assistantMessage],
        };
        return [updated, ...current.filter((conversation) => conversation.id !== activeId)];
      });
    } else {
      newConversationCount.current += 1;
      const id = `new-${Date.now()}-${newConversationCount.current}`;
      const baseTitle = text.length > 38 ? `${text.slice(0, 37)}...` : text;
      setConversations((current) => {
        const title = current.some((conversation) => conversation.title.toLocaleLowerCase("id-ID") === baseTitle.toLocaleLowerCase("id-ID"))
          ? `${baseTitle} (baru)`
          : baseTitle;
        return [
          {
            id,
            title,
            day: "today",
            time,
            messages: [userMessage, assistantMessage],
          },
          ...current,
        ];
      });
      setActiveId(id);
    }

    setMode("chat");
    setDraft("");
  }

  const showCompact = isOpen && !isFullscreen;

  return (
    <>
      {!isFullscreen && (
        <button
          ref={launcherRef}
          type="button"
          className={styles.launcher}
          aria-label={isOpen ? "Asisten AI terbuka, 1 notifikasi" : "Buka Asisten AI, 1 notifikasi"}
          aria-expanded={isOpen}
          aria-controls={isOpen ? "assistant-widget" : undefined}
          onClick={() => setIsOpen((open) => !open)}
        >
          <MessageSquare size={22} aria-hidden="true" />
          <span className={styles.notificationBadge} aria-hidden="true">1</span>
        </button>
      )}

      {showCompact && (
        <section
          id="assistant-widget"
          className={styles.widget}
          role="dialog"
          aria-labelledby="assistant-title-compact"
        >
          <ChatHeader
            mode={mode}
            onNewChat={startNewChat}
            onShowHistory={() => setMode("history")}
            onExpand={() => setIsFullscreen(true)}
            onMinimize={() => setIsFullscreen(false)}
            onClose={closeAssistant}
          />
          {mode === "history" ? (
            <HistoryPanel
              conversations={conversations}
              activeId={activeId}
              search={search}
              onSearchChange={setSearch}
              onSelect={selectConversation}
              onNewChat={startNewChat}
            />
          ) : (
            <ConversationContent
              mode={mode}
              conversation={activeConversation}
              draft={draft}
              onDraftChange={setDraft}
              onSend={sendMessage}
            />
          )}
        </section>
      )}

      {isOpen && isFullscreen && (
        <section
          className={styles.fullscreen}
          role="dialog"
          aria-labelledby="assistant-title-full"
        >
          <HistoryPanel
            conversations={conversations}
            activeId={activeId}
            search={search}
            onSearchChange={setSearch}
            onSelect={selectConversation}
            onNewChat={startNewChat}
            fullscreen
          />
          <div className={styles.fullscreenChat}>
            <ChatHeader
              mode={mode}
              onNewChat={startNewChat}
              onShowHistory={() => setMode("history")}
              onExpand={() => setIsFullscreen(true)}
              onMinimize={() => setIsFullscreen(false)}
              onClose={closeAssistant}
              fullscreen
            />
            <ConversationContent
              mode={mode === "new" ? "new" : "chat"}
              conversation={activeConversation}
              draft={draft}
              onDraftChange={setDraft}
              onSend={sendMessage}
              fullscreen
            />
          </div>
        </section>
      )}
    </>
  );
}
