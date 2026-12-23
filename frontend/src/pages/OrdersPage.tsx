import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import {
  Calendar,
  CheckCircle2,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ClipboardCheck,
  Clock,
  CreditCard,
  FileSpreadsheet,
  Package,
  Plus,
  Search,
  ShieldCheck,
  Sparkles,
} from "lucide-react";
import AssistantWidget from "../components/AssistantWidget";
import CreateOrderModal from "../components/CreateOrderModal";
import OrderReceiptDrawer, {
  ORDER_STATUS_META,
  QC_BADGE_META,
  formatRupiah,
  getOrderTotals,
  type OrderRecord,
  type OrderStatus,
  type PaymentMethod,
  type QcStatus,
} from "../components/OrderReceiptDrawer";

type TabFilter =
  | "semua"
  | "belum_bayar"
  | "perlu_dikemas"
  | "dikirim"
  | "selesai"
  | "dibatalkan";

type DateRangeFilter = "all" | "today" | "24h" | "7d" | "dec2026";

const INITIAL_ORDERS: OrderRecord[] = [
  {
    id: "ord-20261221-04",
    orderNumber: "ORD-20261221-04",
    isStuck: true,
    customerName: "Andi Wijaya",
    isRepeatCustomer: true,
    phone: "+6281234567xx",
    city: "Jakarta Selatan",
    address: "Jl. Kemang Raya No. 45, Jakarta Selatan 12730",
    dateLabel: "21 Des 2026, 08:30",
    receiptDateLabel: "21/12/2026 08:30 WIB",
    isoDate: "2026-12-21",
    status: "perlu_dikemas",
    paymentMethod: "QRIS",
    qcStatus: "Pass",
    qcVerifier: "Verified by SPV",
    qcNote: "Jahitan rapi, kain lolos defect",
    qcHistory: [
      {
        time: "21 Des 2026, 09:10",
        actor: "SPV QC (Rina)",
        status: "Pass",
        note: "Jahitan rapi, kancing utuh, kain lolos inspeksi defect.",
      },
      {
        time: "21 Des 2026, 08:42",
        actor: "Admin Gudang",
        status: "Recheck",
        note: "Masuk pengecekan awal sebelum pengemasan prioritas.",
      },
    ],
    aiFlag: "Stuck >24h",
    note: "Mohon packing bubble wrap tebal, untuk kado.",
    shippingFee: 12000,
    courierLabel: "Reguler (JNE / J&T)",
    overrideItemTotal: 345000,
    overrideGrandTotal: 342000,
    items: [
      {
        id: "item-04-1",
        sku: "KML-NVY-L",
        name: "Kemeja Oversize Linen Navy",
        price: 185000,
        discount: 15000,
        qty: 1,
        qcStatus: "Pass",
      },
      {
        id: "item-04-2",
        sku: "CHN-CRM-L",
        name: "Celana Chino Cream Size L",
        price: 175000,
        discount: 0,
        qty: 1,
        qcStatus: "Pass",
      },
    ],
  },
  {
    id: "ord-20261221-08",
    orderNumber: "ORD-20261221-08",
    isStuck: false,
    customerName: "Siti Aminah",
    isRepeatCustomer: false,
    phone: "+6281398761xx",
    city: "Bandung",
    address: "Jl. Dago Asri No. 12, Bandung 40135",
    dateLabel: "21 Des 2026, 10:15",
    receiptDateLabel: "21/12/2026 10:15 WIB",
    isoDate: "2026-12-21",
    status: "perlu_dikemas",
    paymentMethod: "Transfer Bank",
    qcStatus: "Pass",
    qcVerifier: "Verified by SPV",
    qcNote: "Warna sesuai katalog, tidak ada noda.",
    qcHistory: [
      {
        time: "21 Des 2026, 10:48",
        actor: "SPV QC (Rina)",
        status: "Pass",
        note: "Lolos cek visual dan ukuran M.",
      },
    ],
    aiFlag: null,
    note: "Kirim sebelum jam 15.00 bila memungkinkan.",
    shippingFee: 14000,
    courierLabel: "Reguler (JNE / J&T)",
    items: [
      {
        id: "item-08-1",
        sku: "TUN-KRM-M",
        name: "Tunik Katun Bordir Cream",
        price: 120000,
        discount: 0,
        qty: 1,
        qcStatus: "Pass",
      },
    ],
  },
  {
    id: "ord-20261221-12",
    orderNumber: "ORD-20261221-12",
    isStuck: false,
    customerName: "Budi Santoso",
    isRepeatCustomer: false,
    phone: "+6285712349xx",
    city: "Surabaya",
    address: "Jl. Dharmawangsa No. 88, Surabaya 60286",
    dateLabel: "21 Des 2026, 11:45",
    receiptDateLabel: "21/12/2026 11:45 WIB",
    isoDate: "2026-12-21",
    status: "perlu_dikemas",
    paymentMethod: "COD",
    qcStatus: "Recheck",
    qcVerifier: "Menunggu Verifikasi Ulang",
    qcNote: "Benang lepas minor pada saku jaket, perlu cek ulang.",
    qcHistory: [
      {
        time: "21 Des 2026, 12:12",
        actor: "Inspector QC (Dimas)",
        status: "Recheck",
        note: "Ditemukan benang lepas minor, diteruskan ke SPV.",
      },
    ],
    aiFlag: null,
    note: "Pastikan resi COD mencantumkan nominal pas.",
    shippingFee: 18000,
    courierLabel: "Reguler (JNE / J&T)",
    items: [
      {
        id: "item-12-1",
        sku: "JKT-DNM-M",
        name: "Jaket Denim Indigo Size M",
        price: 295000,
        discount: 0,
        qty: 1,
        qcStatus: "Recheck",
      },
      {
        id: "item-12-2",
        sku: "KOS-HTM-L",
        name: "Kaos Polos Cotton Combed Hitam",
        price: 95000,
        discount: 0,
        qty: 2,
        qcStatus: "Pass",
      },
    ],
    overrideItemTotal: 580000,
  },
  {
    id: "ord-20261220-19",
    orderNumber: "ORD-20261220-19",
    isStuck: false,
    customerName: "Lestari Putri",
    isRepeatCustomer: false,
    phone: "+6282188812xx",
    city: "Yogyakarta",
    address: "Jl. Kaliurang Km 5 No. 23, Sleman, Yogyakarta",
    dateLabel: "20 Des 2026, 16:20",
    receiptDateLabel: "20/12/2026 16:20 WIB",
    isoDate: "2026-12-20",
    status: "perlu_dikemas",
    paymentMethod: "QRIS",
    qcStatus: "Fail",
    qcVerifier: "Flagged by QC",
    qcNote: "Resleting macet pada batch produksi #B-14, harap tahan pengiriman.",
    qcHistory: [
      {
        time: "20 Des 2026, 17:05",
        actor: "Inspector QC (Dimas)",
        status: "Fail",
        note: "Resleting tidak tertutup rapat. Direkomendasikan tukar stok baru.",
      },
    ],
    aiFlag: "QC Fail Hold",
    note: "Jangan sampai terlambat untuk acara akhir pekan.",
    shippingFee: 16000,
    courierLabel: "Express (SiCepat BEST)",
    items: [
      {
        id: "item-19-1",
        sku: "DRS-OLV-S",
        name: "Midi Dress Linen Olive S",
        price: 245000,
        discount: 0,
        qty: 1,
        qcStatus: "Fail",
      },
      {
        id: "item-19-2",
        sku: "CRD-BEG-M",
        name: "Cardigan Rajut Beige M",
        price: 165000,
        discount: 0,
        qty: 1,
        qcStatus: "Pass",
      },
    ],
  },
  {
    id: "ord-20261221-15",
    orderNumber: "ORD-20261221-15",
    isStuck: false,
    customerName: "Rian Hidayat",
    isRepeatCustomer: false,
    phone: "+6287833451xx",
    city: "Depok",
    address: "Jl. Margonda Raya No. 102, Depok 16424",
    dateLabel: "21 Des 2026, 14:00",
    receiptDateLabel: "21/12/2026 14:00 WIB",
    isoDate: "2026-12-21",
    status: "perlu_dikemas",
    paymentMethod: "Transfer Bank",
    qcStatus: "Pass",
    qcVerifier: "Verified by SPV",
    qcNote: "Jahitan rapi, sablon bersih, siap kirim.",
    qcHistory: [
      {
        time: "21 Des 2026, 14:22",
        actor: "SPV QC (Rina)",
        status: "Pass",
        note: "Lolos pemeriksaan akhir.",
      },
    ],
    aiFlag: null,
    note: "",
    shippingFee: 12000,
    courierLabel: "Reguler (JNE / J&T)",
    items: [
      {
        id: "item-15-1",
        sku: "KOS-HTM-M",
        name: "Kaos Polos Cotton Combed Hitam",
        price: 85000,
        discount: 0,
        qty: 1,
        qcStatus: "Pass",
      },
    ],
  },
  {
    id: "ord-20261222-03",
    orderNumber: "ORD-20261222-03",
    isStuck: false,
    customerName: "Nadia Rahma",
    isRepeatCustomer: true,
    phone: "+6281122334xx",
    city: "Tangerang",
    address: "BSD City Blok E3 No. 9, Tangerang Selatan",
    dateLabel: "22 Des 2026, 09:10",
    receiptDateLabel: "22/12/2026 09:10 WIB",
    isoDate: "2026-12-22",
    status: "belum_bayar",
    paymentMethod: "Transfer Bank",
    qcStatus: "Pass",
    qcVerifier: "Menunggu Pembayaran",
    qcNote: "Stok sudah di-reserve 24 jam.",
    qcHistory: [
      {
        time: "22 Des 2026, 09:12",
        actor: "Sistem",
        status: "Pass",
        note: "Menunggu konfirmasi transfer BCA.",
      },
    ],
    aiFlag: null,
    note: "Menunggu bukti transfer.",
    shippingFee: 12000,
    courierLabel: "Reguler (JNE / J&T)",
    items: [
      {
        id: "item-22-1",
        sku: "TBG-KNV-01",
        name: "Totebag Kanvas Natural Tebal",
        price: 65000,
        discount: 5000,
        qty: 2,
        qcStatus: "Pass",
      },
    ],
  },
  {
    id: "ord-20261219-28",
    orderNumber: "ORD-20261219-28",
    isStuck: false,
    customerName: "Fajar Pratama",
    isRepeatCustomer: false,
    phone: "+6281655442xx",
    city: "Semarang",
    address: "Jl. Pandanaran No. 31, Semarang 50241",
    dateLabel: "19 Des 2026, 15:40",
    receiptDateLabel: "19/12/2026 15:40 WIB",
    isoDate: "2026-12-19",
    status: "dikirim",
    paymentMethod: "QRIS",
    qcStatus: "Pass",
    qcVerifier: "Verified by SPV",
    qcNote: "Diserahkan ke kurir JNE.",
    qcHistory: [
      {
        time: "19 Des 2026, 16:30",
        actor: "SPV QC (Rina)",
        status: "Pass",
        note: "Paket disegel dan diserahkan ke kurir.",
      },
    ],
    aiFlag: null,
    note: "Hubungi penerima saat kurir tiba.",
    shippingFee: 15000,
    courierLabel: "Reguler (JNE / J&T)",
    items: [
      {
        id: "item-19d-1",
        sku: "CHN-CRM-L",
        name: "Celana Chino Cream Size L",
        price: 175000,
        discount: 0,
        qty: 1,
        qcStatus: "Pass",
      },
    ],
  },
  {
    id: "ord-20261218-11",
    orderNumber: "ORD-20261218-11",
    isStuck: false,
    customerName: "Dina Kartika",
    isRepeatCustomer: true,
    phone: "+6285611998xx",
    city: "Jakarta Pusat",
    address: "Jl. Cikini Raya No. 70, Jakarta Pusat 10330",
    dateLabel: "18 Des 2026, 13:05",
    receiptDateLabel: "18/12/2026 13:05 WIB",
    isoDate: "2026-12-18",
    status: "selesai",
    paymentMethod: "QRIS",
    qcStatus: "Pass",
    qcVerifier: "Verified by SPV",
    qcNote: "Diterima pelanggan tanpa kendala.",
    qcHistory: [
      {
        time: "18 Des 2026, 13:45",
        actor: "SPV QC (Rina)",
        status: "Pass",
        note: "Lolos QC dan sudah selesai dikirim.",
      },
    ],
    aiFlag: null,
    note: "Terima kasih.",
    shippingFee: 12000,
    courierLabel: "Reguler (JNE / J&T)",
    items: [
      {
        id: "item-18s-1",
        sku: "KML-NVY-L",
        name: "Kemeja Oversize Linen Navy",
        price: 185000,
        discount: 15000,
        qty: 1,
        qcStatus: "Pass",
      },
    ],
  },
];

const BASE_TAB_COUNTS: Record<TabFilter, number> = {
  semua: 170,
  belum_bayar: 8,
  perlu_dikemas: 18,
  dikirim: 24,
  selesai: 142,
  dibatalkan: 6,
};

const TAB_OPTIONS: Array<{ key: TabFilter; label: string }> = [
  { key: "semua", label: "Semua" },
  { key: "belum_bayar", label: "Belum Bayar" },
  { key: "perlu_dikemas", label: "Perlu Dikemas" },
  { key: "dikirim", label: "Dikirim" },
  { key: "selesai", label: "Selesai" },
  { key: "dibatalkan", label: "Dibatalkan / Komplain" },
];

export default function OrdersPage({ themeControl }: { themeControl?: ReactNode }) {
  const [orders, setOrders] = useState<OrderRecord[]>(INITIAL_ORDERS);
  const [activeTab, setActiveTab] = useState<TabFilter>("perlu_dikemas");
  const [searchQuery, setSearchQuery] = useState("");
  const [dateFilter, setDateFilter] = useState<DateRangeFilter>("all");
  const [paymentFilter, setPaymentFilter] = useState<"all" | PaymentMethod>("all");
  const [qcFilter, setQcFilter] = useState<"all" | QcStatus>("all");
  const [onlyStuck, setOnlyStuck] = useState(false);

  const [showAiSuggestions, setShowAiSuggestions] = useState(false);
  const [tableLoading, setTableLoading] = useState(true);
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [currentPage, setCurrentPage] = useState(1);

  const [activeOrderId, setActiveOrderId] = useState<string | null>(null);
  const [createModalOpen, setCreateModalOpen] = useState(false);
  const [toast, setToast] = useState<{ message: string; tone: "info" | "success" | "warn" } | null>(null);

  const [addedDeltaByStatus, setAddedDeltaByStatus] = useState<Record<OrderStatus, number>>({
    belum_bayar: 0,
    perlu_dikemas: 0,
    dikirim: 0,
    selesai: 0,
    dibatalkan: 0,
  });

  const rowRefs = useRef<Record<string, HTMLTableRowElement | null>>({});
  const shimmerTimer = useRef<number | null>(null);
  const toastTimer = useRef<number | null>(null);

  useEffect(() => {
    shimmerTimer.current = window.setTimeout(() => setTableLoading(false), 400);
    return () => {
      if (shimmerTimer.current) window.clearTimeout(shimmerTimer.current);
      if (toastTimer.current) window.clearTimeout(toastTimer.current);
    };
  }, []);

  function showToast(message: string, tone: "info" | "success" | "warn" = "info") {
    setToast({ message, tone });
    if (toastTimer.current) window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), 3200);
  }

  function triggerTableShimmer() {
    setTableLoading(true);
    if (shimmerTimer.current) window.clearTimeout(shimmerTimer.current);
    shimmerTimer.current = window.setTimeout(() => setTableLoading(false), 450);
  }

  function handleTabChange(nextTab: TabFilter) {
    if (nextTab === activeTab && !onlyStuck) return;
    setActiveTab(nextTab);
    setOnlyStuck(false);
    setCurrentPage(1);
    setSelectedIds([]);
    triggerTableShimmer();
  }

  function handleToggleStuckFilter() {
    setOnlyStuck((prev) => {
      const next = !prev;
      if (next) setActiveTab("semua");
      return next;
    });
    setCurrentPage(1);
    triggerTableShimmer();
  }

  function resetAllFilters() {
    setActiveTab("perlu_dikemas");
    setSearchQuery("");
    setDateFilter("all");
    setPaymentFilter("all");
    setQcFilter("all");
    setOnlyStuck(false);
    setCurrentPage(1);
    triggerTableShimmer();
  }

  const tabCounts = useMemo<Record<TabFilter, number>>(() => {
    const totalAdded = Object.values(addedDeltaByStatus).reduce((sum, n) => sum + n, 0);
    return {
      semua: BASE_TAB_COUNTS.semua + totalAdded,
      belum_bayar: BASE_TAB_COUNTS.belum_bayar + addedDeltaByStatus.belum_bayar,
      perlu_dikemas: BASE_TAB_COUNTS.perlu_dikemas + addedDeltaByStatus.perlu_dikemas,
      dikirim: BASE_TAB_COUNTS.dikirim + addedDeltaByStatus.dikirim,
      selesai: BASE_TAB_COUNTS.selesai + addedDeltaByStatus.selesai,
      dibatalkan: BASE_TAB_COUNTS.dibatalkan + addedDeltaByStatus.dibatalkan,
    };
  }, [addedDeltaByStatus]);

  const filteredOrders = useMemo(() => {
    const query = searchQuery.trim().toLocaleLowerCase("id-ID");
    return orders.filter((order) => {
      if (activeTab !== "semua" && order.status !== activeTab) return false;
      if (onlyStuck && !order.isStuck && order.aiFlag !== "Stuck >24h") return false;
      if (paymentFilter !== "all" && order.paymentMethod !== paymentFilter) return false;
      if (qcFilter !== "all" && order.qcStatus !== qcFilter) return false;
      if (dateFilter === "today" && order.isoDate !== "2026-12-23") return false;
      if (dateFilter === "24h" && order.isoDate < "2026-12-21") return false;
      if (dateFilter === "7d" && order.isoDate < "2026-12-16") return false;
      if (query) {
        const hay = `${order.orderNumber} ${order.customerName} ${order.phone} ${order.city}`.toLocaleLowerCase("id-ID");
        if (!hay.includes(query)) return false;
      }
      return true;
    });
  }, [orders, activeTab, onlyStuck, paymentFilter, qcFilter, dateFilter, searchQuery]);

  const activeOrder = useMemo(
    () => orders.find((item) => item.id === activeOrderId) ?? null,
    [orders, activeOrderId],
  );

  const stuckOrderCount = useMemo(
    () => orders.filter((item) => item.isStuck || item.aiFlag === "Stuck >24h").length,
    [orders],
  );

  const pageSize = 5;
  const totalPages = Math.max(
    1,
    activeTab === "perlu_dikemas" &&
      !searchQuery &&
      dateFilter === "all" &&
      paymentFilter === "all" &&
      qcFilter === "all" &&
      !onlyStuck
      ? 4
      : Math.ceil(filteredOrders.length / pageSize),
  );
  const paginatedOrders = useMemo(() => {
    const start = (currentPage - 1) * pageSize;
    return filteredOrders.slice(start, start + pageSize);
  }, [filteredOrders, currentPage]);

  const allVisibleSelected =
    paginatedOrders.length > 0 &&
    paginatedOrders.every((order) => selectedIds.includes(order.id));

  function toggleSelectAll() {
    if (allVisibleSelected) {
      setSelectedIds((prev) =>
        prev.filter((id) => !paginatedOrders.some((order) => order.id === id)),
      );
    } else {
      setSelectedIds((prev) => {
        const set = new Set([...prev, ...paginatedOrders.map((order) => order.id)]);
        return Array.from(set);
      });
    }
  }

  function toggleRowSelection(orderId: string) {
    setSelectedIds((prev) =>
      prev.includes(orderId) ? prev.filter((id) => id !== orderId) : [...prev, orderId],
    );
  }

  function handlePackOrder(orderId: string) {
    const target = orders.find((item) => item.id === orderId);
    if (!target) return;
    if (target.qcStatus === "Fail") {
      showToast(
        `Pesanan #${target.orderNumber} gagal QC. Tahan atau minta recheck QC sebelum dikemas.`,
        "warn",
      );
      return;
    }
    setOrders((prev) =>
      prev.map((item) =>
        item.id === orderId
          ? { ...item, status: "dikirim", isStuck: false, aiFlag: null }
          : item,
      ),
    );
    setAddedDeltaByStatus((prev) => ({
      ...prev,
      [target.status]: prev[target.status] - 1,
      dikirim: prev.dikirim + 1,
    }));
    setActiveOrderId(null);
    showToast(`Pesanan #${target.orderNumber} ditandai siap kirim.`, "success");
  }

  function handleHoldOrder(orderId: string) {
    const target = orders.find((item) => item.id === orderId);
    if (!target) return;
    setOrders((prev) =>
      prev.map((item) =>
        item.id === orderId ? { ...item, aiFlag: "Hold Manual" } : item,
      ),
    );
    showToast(`Pesanan #${target.orderNumber} berhasil ditahan (Hold).`, "warn");
  }

  function handleRequestRecheck(orderId: string) {
    const target = orders.find((item) => item.id === orderId);
    if (!target) return;
    const nowLabel = "23 Des 2026, baru saja";
    setOrders((prev) =>
      prev.map((item) =>
        item.id === orderId
          ? {
              ...item,
              qcStatus: "Recheck",
              qcVerifier: "Menunggu Verifikasi Ulang",
              qcHistory: [
                {
                  time: nowLabel,
                  actor: "Mey (Admin)",
                  status: "Recheck",
                  note: "Permintaan recheck QC dikirim dari halaman pesanan.",
                },
                ...item.qcHistory,
              ],
            }
          : item,
      ),
    );
    showToast(`Permintaan recheck QC dikirim untuk #${target.orderNumber}.`, "info");
  }

  function handlePrintLabel(order: OrderRecord) {
    showToast(`Menyiapkan pratinjau label pengiriman #${order.orderNumber}.`, "info");
    window.setTimeout(() => window.print(), 250);
  }

  function handleCreateOrder(
    newOrder: OrderRecord,
    options: { sendWa: boolean; queueQc: boolean },
  ) {
    setOrders((prev) => [newOrder, ...prev]);
    setAddedDeltaByStatus((prev) => ({
      ...prev,
      [newOrder.status]: prev[newOrder.status] + 1,
    }));
    setActiveTab(newOrder.status === "belum_bayar" ? "belum_bayar" : "perlu_dikemas");
    setOnlyStuck(false);
    setCurrentPage(1);

    const extras: string[] = [];
    if (options.sendWa) extras.push("invoice WA terjadwal");
    if (options.queueQc) extras.push("masuk antrean QC");
    const extraText = extras.length > 0 ? ` (${extras.join(", ")})` : "";
    showToast(`Pesanan #${newOrder.orderNumber} dibuat${extraText}.`, "success");
  }

  function handleExportCsv() {
    if (filteredOrders.length === 0) {
      showToast("Tidak ada pesanan pada filter saat ini untuk diekspor.", "warn");
      return;
    }
    const headers = [
      "No. Pesanan",
      "Pelanggan",
      "Telepon",
      "Kota",
      "Tanggal",
      "Total Item",
      "Nominal",
      "Status",
      "Metode Bayar",
      "Status QC",
      "Flag AI",
    ];
    const rows = filteredOrders.map((order) => {
      const totals = getOrderTotals(order);
      return [
        `#${order.orderNumber}`,
        order.customerName,
        order.phone,
        order.city,
        order.dateLabel,
        String(totals.totalQty),
        String(totals.itemNetTotal),
        ORDER_STATUS_META[order.status].label,
        order.paymentMethod,
        order.qcStatus,
        order.aiFlag ?? "-",
      ]
        .map((cell) => `"${cell.replace(/"/g, '""')}"`)
        .join(",");
    });
    // Prefix UTF-8 BOM so Excel opens Indonesian characters without mojibake.
    const csv = `\uFEFF${[headers.join(","), ...rows].join("\r\n")}`;
    const blob = new Blob([csv], { type: "text/csv;charset=utf-8;" });
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url;
    link.download = `pesanan-${activeTab}.csv`;
    link.click();
    URL.revokeObjectURL(url);
    showToast(`${filteredOrders.length} pesanan diekspor ke pesanan-${activeTab}.csv.`, "success");
  }

  const displayingTotal =
    activeTab === "perlu_dikemas" &&
    !searchQuery &&
    dateFilter === "all" &&
    paymentFilter === "all" &&
    qcFilter === "all" &&
    !onlyStuck
      ? tabCounts.perlu_dikemas
      : filteredOrders.length;

  const listSubtitle = onlyStuck
    ? `${filteredOrders.length} Pesanan Stuck (>24 jam)`
    : activeTab === "perlu_dikemas"
      ? `${tabCounts.perlu_dikemas} Pesanan Perlu Dikemas`
      : activeTab === "semua"
        ? `${displayingTotal} Total Pesanan (data contoh)`
        : `${displayingTotal} Pesanan ${TAB_OPTIONS.find((t) => t.key === activeTab)?.label ?? ""}`;

  const kpiCards = [
    {
      key: "dikemas",
      label: "Perlu Dikemas",
      value: tabCounts.perlu_dikemas,
      footer: "4 prioritas hari ini",
      footerTone: "text-[#475569] dark:text-slate-300",
      Icon: Package,
      onClick: () => handleTabChange("perlu_dikemas"),
    },
    {
      key: "qc",
      label: "Perlu Cek QC",
      value: 7 + orders.filter((o) => o.qcStatus === "Recheck").length - 1,
      footer: "Belum diperiksa",
      footerTone: "text-[#475569] dark:text-slate-300",
      Icon: ClipboardCheck,
      onClick: () => {
        setActiveTab("semua");
        setQcFilter("Recheck");
        setOnlyStuck(false);
        triggerTableShimmer();
      },
    },
    {
      key: "stuck",
      label: "Stuck / Terlambat",
      value: Math.max(stuckOrderCount + 2, 0),
      footer: ">24 jam belum dikemas, flagged by AI",
      footerTone: "text-[#B45309] dark:text-amber-300",
      Icon: Clock,
      onClick: handleToggleStuckFilter,
    },
    {
      key: "selesai",
      label: "Selesai",
      value: tabCounts.selesai,
      footer: "Bulan ini",
      footerTone: "text-[#475569] dark:text-slate-300",
      Icon: CheckCircle2,
      onClick: () => handleTabChange("selesai"),
    },
  ];

  const isDrawerOpen = Boolean(activeOrder);

  return (
    <>
      <div
        data-tw-reset
        className={`flex min-w-0 flex-col gap-4 pb-24 font-ui transition-transform duration-300 ease-out origin-center ${
          isDrawerOpen ? "lg:scale-[0.97]" : "scale-100"
        }`}
      >
        <header className="flex flex-wrap items-start justify-between gap-3 animate-order-fade-up">
          <div className="min-w-0 flex-1">
            <p className="m-0 text-[11px] font-bold uppercase tracking-[0.06em] text-[#64748B] dark:text-slate-400">
              MANAJEMEN PESANAN
            </p>
            <h1 className="m-0 mt-1 font-display text-[clamp(26px,3.2vw,34px)] font-extrabold leading-tight tracking-tight text-[#0F172A] dark:text-white">
              Pesanan
            </h1>
            <p className="m-0 mt-1 max-w-2xl text-[13.5px] leading-relaxed text-[#475569] dark:text-slate-300">
              Kelola dan pantau seluruh pesanan masuk, status pengiriman, dan validasi kualitas produk.
            </p>
          </div>

          <div className="flex shrink-0 items-center gap-2.5">
            <button
              type="button"
              onClick={() => setCreateModalOpen(true)}
              className="inline-flex min-h-[44px] items-center gap-2 rounded-xl border border-[#1D4ED8]/20 bg-[#2563EB] px-4 text-[13.5px] font-bold text-white shadow-[0_2px_8px_rgba(37,99,235,0.16)] transition-all duration-200 ease-out hover:bg-[#1D4ED8] hover:shadow-[0_4px_12px_rgba(37,99,235,0.22)] active:scale-[0.97]"
            >
              <Plus size={17} strokeWidth={2.5} aria-hidden="true" />
              <span>Buat Pesanan</span>
            </button>
            {themeControl}
          </div>
        </header>

        <section
          className="grid grid-cols-1 gap-3.5 sm:grid-cols-2 xl:grid-cols-4 animate-order-fade-up"
          style={{ animationDelay: "60ms" }}
          aria-label="Ringkasan status pesanan"
        >
          {kpiCards.map(({ key, label, value, footer, footerTone, Icon, onClick }) => (
            <button
              key={key}
              type="button"
              onClick={onClick}
              className="group flex min-w-0 flex-col overflow-hidden rounded-2xl border border-[#E2E8F0] bg-white p-0 text-left transition-all duration-200 ease-out hover:border-[#2563EB]/35 hover:shadow-sm active:scale-[0.985] dark:border-slate-700 dark:bg-[#15243A]"
            >
              <div className="flex w-full flex-col gap-2 p-3.5">
                <div className="flex w-full items-start justify-between gap-2">
                  <span className="text-[13px] font-semibold text-[#334155] dark:text-slate-200">
                    {label}
                  </span>
                  <span
                    className="grid h-8 w-8 shrink-0 place-items-center rounded-lg border border-[#2563EB]/25 bg-[#2563EB]/5 text-[#2563EB] dark:border-blue-400/30 dark:bg-blue-500/15 dark:text-blue-300"
                    aria-hidden="true"
                  >
                    <Icon size={17} />
                  </span>
                </div>
                <div className="flex items-baseline gap-1.5">
                  <strong className="font-display text-[clamp(26px,2.4vw,30px)] font-extrabold leading-none text-[#0F172A] dark:text-white">
                    {value}
                  </strong>
                  <span className="text-[12px] font-medium text-[#64748B] dark:text-slate-400">
                    Pesanan
                  </span>
                </div>
              </div>
              <div
                className={`w-full border-t border-[#2563EB]/25 bg-[#EAF1FE] px-3.5 py-2 text-[11.5px] font-medium dark:border-blue-500/25 dark:bg-[#1B2F4E] ${footerTone}`}
              >
                {footer}
              </div>
            </button>
          ))}
        </section>

        <section
          className="relative rounded-xl border border-[#BFDBFE]/80 bg-gradient-to-r from-0% from-[#EEF4FF] via-50% via-[#F8F5EE] to-100% to-[#FEF6EB] p-4 animate-order-fade-up dark:border-blue-900/70 dark:from-[#162744] dark:via-[#18263C] dark:to-[#24231E]"
          style={{ animationDelay: "120ms" }}
          aria-label="Peringatan AI Assist"
        >
          <div className="flex items-start gap-2.5">
            <Sparkles
              size={18}
              className="mt-0.5 shrink-0 text-[#2563EB] dark:text-blue-400"
              aria-hidden="true"
            />
            <div className="flex min-w-0 flex-1 flex-col gap-2">
              <h2 className="m-0 font-display text-[14px] font-bold text-[#0F172A] dark:text-white">
                AI Assist Alert: 3 Pesanan Stuck &amp; 1 Potensi QC Error
              </h2>
              <ul className="m-0 flex list-none flex-col gap-1 p-0 text-[12.5px] leading-relaxed text-[#334155] dark:text-slate-300">
                <li>
                  3 pesanan berstatus dibayar &gt;24 jam belum dikemas (prioritas: #ORD-20261221-04, #ORD-20261221-08)
                </li>
                <li>
                  1 pesanan terdeteksi QC Failed/Recheck masuk antrean siap kirim (#ORD-20261220-19) - Harap tahan pengiriman!
                </li>
              </ul>
              <div className="flex flex-wrap items-center gap-2 pt-0.5">
                <button
                  type="button"
                  onClick={handleToggleStuckFilter}
                  aria-pressed={onlyStuck}
                  className={`min-h-[44px] rounded-lg border px-3.5 text-[12px] font-semibold transition-colors active:scale-[0.97] ${
                    onlyStuck
                      ? "border-[#2563EB] bg-[#2563EB] text-white"
                      : "border-[#E2E8F0] bg-white text-[#0F172A] hover:bg-slate-50 dark:border-slate-600 dark:bg-[#15243A] dark:text-slate-100"
                  }`}
                >
                  {onlyStuck ? "Tampilkan Semua Pesanan" : "Filter Pesanan Stuck"}
                </button>
                <button
                  type="button"
                  onClick={() => setShowAiSuggestions((prev) => !prev)}
                  aria-expanded={showAiSuggestions}
                  className="min-h-[44px] rounded-lg border border-[#E2E8F0] bg-white px-3.5 text-[12px] font-semibold text-[#0F172A] hover:bg-slate-50 active:scale-[0.97] dark:border-slate-600 dark:bg-[#15243A] dark:text-slate-100"
                >
                  Saran Tindakan AI
                </button>
              </div>

              {showAiSuggestions && (
                <div className="mt-1 rounded-xl border border-[#BFDBFE] bg-white/90 p-3 dark:border-blue-900 dark:bg-[#0E1728]/90">
                  <p className="m-0 mb-2 text-[12px] font-bold text-[#0F172A] dark:text-white">
                    Rekomendasi prioritas (berdasarkan data contoh):
                  </p>
                  <div className="flex flex-col gap-2">
                    <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg bg-[#FEF3C7]/60 px-3 py-2 text-[12px] text-[#92400E] dark:bg-amber-950/50 dark:text-amber-200">
                      <span>Prioritaskan packing #ORD-20261221-04 (Andi Wijaya, &gt;24 jam).</span>
                      <button
                        type="button"
                        onClick={() => setActiveOrderId("ord-20261221-04")}
                        className="min-h-[44px] rounded-md border border-[#F59E0B]/40 bg-white px-2.5 py-1 text-[11.5px] font-semibold text-[#92400E] hover:bg-amber-50 dark:bg-slate-800 dark:text-amber-200"
                      >
                        Buka Detail
                      </button>
                    </div>
                    <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg bg-[#FFF1F2] px-3 py-2 text-[12px] text-[#BE123C] dark:bg-rose-950/50 dark:text-rose-200">
                      <span>Tahan pengiriman #ORD-20261220-19 (QC Fail resleting macet).</span>
                      <button
                        type="button"
                        onClick={() => setActiveOrderId("ord-20261220-19")}
                        className="min-h-[44px] rounded-md border border-[#FB7185]/40 bg-white px-2.5 py-1 text-[11.5px] font-semibold text-[#BE123C] hover:bg-rose-50 dark:bg-slate-800 dark:text-rose-200"
                      >
                        Cek &amp; Tahan
                      </button>
                    </div>
                  </div>
                </div>
              )}
            </div>
          </div>
        </section>

        <nav
          className="flex items-center gap-2 overflow-x-auto pb-1 animate-order-fade-up"
          style={{ animationDelay: "160ms" }}
          aria-label="Filter status pesanan"
        >
          {TAB_OPTIONS.map((tab) => {
            const isActive = activeTab === tab.key && !onlyStuck;
            return (
              <button
                key={tab.key}
                type="button"
                aria-pressed={isActive}
                onClick={() => handleTabChange(tab.key)}
                className={`inline-flex min-h-[40px] shrink-0 items-center gap-2 rounded-full border-0 px-3.5 text-[13px] font-semibold whitespace-nowrap transition-colors active:scale-[0.97] ${
                  isActive
                    ? "bg-[#2563EB] text-white shadow-[0_2px_8px_rgba(37,99,235,0.16)]"
                    : "bg-transparent text-[#334155] hover:bg-white/60 dark:text-slate-300 dark:hover:bg-slate-800/70"
                }`}
              >
                <span>{tab.label}</span>
                <span
                  className={`inline-flex min-w-[24px] items-center justify-center rounded-full px-1.5 py-0.5 text-[11px] font-bold ${
                    isActive
                      ? "bg-white text-[#2563EB]"
                      : "border border-[#E2E8F0] bg-white/90 text-[#475569] dark:border-slate-700 dark:bg-[#15243A] dark:text-slate-300"
                  }`}
                >
                  {tabCounts[tab.key]}
                </span>
              </button>
            );
          })}
        </nav>

        <section
          className="flex flex-wrap items-center justify-between gap-2.5 animate-order-fade-up"
          style={{ animationDelay: "200ms" }}
          aria-label="Pencarian dan filter pesanan"
        >
          <div className="flex min-w-0 flex-1 flex-wrap items-center gap-2.5">
            <label className="flex h-11 min-w-[220px] flex-1 max-w-md items-center gap-2 rounded-xl border border-[#E2E8F0] bg-white px-3 focus-within:border-[#2563EB] focus-within:ring-2 focus-within:ring-[#2563EB]/15 dark:border-slate-700 dark:bg-[#15243A]">
              <Search size={16} className="shrink-0 text-[#64748B]" aria-hidden="true" />
              <span className="sr-only">Cari pesanan</span>
              <input
                type="search"
                value={searchQuery}
                onChange={(event) => {
                  setSearchQuery(event.target.value);
                  setCurrentPage(1);
                }}
                placeholder="Cari no. pesanan, nama pelanggan..."
                className="w-full min-w-0 border-0 bg-transparent text-[13px] text-[#0F172A] outline-none placeholder:text-[#94A3B8] dark:text-white"
              />
            </label>

            <div className="relative flex h-11 items-center rounded-xl border border-[#E2E8F0] bg-white px-3 dark:border-slate-700 dark:bg-[#15243A]">
              <Calendar size={15} className="pointer-events-none mr-2 shrink-0 text-[#475569] dark:text-slate-300" aria-hidden="true" />
              <select
                aria-label="Filter rentang tanggal"
                value={dateFilter}
                onChange={(event) => {
                  setDateFilter(event.target.value as DateRangeFilter);
                  setCurrentPage(1);
                  triggerTableShimmer();
                }}
                className="appearance-none border-0 bg-transparent pr-5 text-[13px] font-medium text-[#0F172A] outline-none dark:text-slate-100"
              >
                <option value="all">Rentang Tanggal</option>
                <option value="today">Hari Ini (23 Des)</option>
                <option value="24h">24 Jam Terakhir</option>
                <option value="7d">7 Hari Terakhir</option>
                <option value="dec2026">Desember 2026</option>
              </select>
              <ChevronDown size={14} className="pointer-events-none absolute right-2.5 text-[#64748B]" aria-hidden="true" />
            </div>

            <div className="relative flex h-11 items-center rounded-xl border border-[#E2E8F0] bg-white px-3 dark:border-slate-700 dark:bg-[#15243A]">
              <CreditCard size={15} className="pointer-events-none mr-2 shrink-0 text-[#475569] dark:text-slate-300" aria-hidden="true" />
              <select
                aria-label="Filter metode pembayaran"
                value={paymentFilter}
                onChange={(event) => {
                  setPaymentFilter(event.target.value as "all" | PaymentMethod);
                  setCurrentPage(1);
                  triggerTableShimmer();
                }}
                className="appearance-none border-0 bg-transparent pr-5 text-[13px] font-medium text-[#0F172A] outline-none dark:text-slate-100"
              >
                <option value="all">Metode Pembayaran</option>
                <option value="QRIS">QRIS</option>
                <option value="Transfer Bank">Transfer Bank</option>
                <option value="COD">COD</option>
              </select>
              <ChevronDown size={14} className="pointer-events-none absolute right-2.5 text-[#64748B]" aria-hidden="true" />
            </div>

            <div className="relative flex h-11 items-center rounded-xl border border-[#E2E8F0] bg-white px-3 dark:border-slate-700 dark:bg-[#15243A]">
              <ShieldCheck size={15} className="pointer-events-none mr-2 shrink-0 text-[#475569] dark:text-slate-300" aria-hidden="true" />
              <select
                aria-label="Filter status QC"
                value={qcFilter}
                onChange={(event) => {
                  setQcFilter(event.target.value as "all" | QcStatus);
                  setCurrentPage(1);
                  triggerTableShimmer();
                }}
                className="appearance-none border-0 bg-transparent pr-5 text-[13px] font-medium text-[#0F172A] outline-none dark:text-slate-100"
              >
                <option value="all">Status QC</option>
                <option value="Pass">Pass</option>
                <option value="Recheck">Recheck</option>
                <option value="Fail">Fail</option>
              </select>
              <ChevronDown size={14} className="pointer-events-none absolute right-2.5 text-[#64748B]" aria-hidden="true" />
            </div>
          </div>

          <button
            type="button"
            onClick={handleExportCsv}
            className="inline-flex h-11 shrink-0 items-center gap-2 rounded-xl border border-[#E2E8F0] bg-white px-3.5 text-[13px] font-semibold text-[#0F172A] hover:bg-slate-50 active:scale-[0.97] dark:border-slate-700 dark:bg-[#15243A] dark:text-slate-100"
          >
            <FileSpreadsheet size={16} className="text-[#15803D] dark:text-emerald-400" aria-hidden="true" />
            <span>Export Excel</span>
          </button>
        </section>

        <section
          className="overflow-hidden rounded-2xl border border-[#E2E8F0] bg-white shadow-[0_1px_3px_rgba(15,23,42,0.04)] animate-order-fade-up dark:border-slate-700 dark:bg-[#15243A]"
          style={{ animationDelay: "240ms" }}
          aria-labelledby="orders-table-heading"
        >
          <div className="flex flex-wrap items-center justify-between gap-2 px-5 pt-4 pb-3">
            <div>
              <h2
                id="orders-table-heading"
                className="m-0 font-display text-[16px] font-bold text-[#0F172A] dark:text-white"
              >
                Daftar Pesanan
              </h2>
              <p className="m-0 mt-0.5 text-[12px] text-[#64748B] dark:text-slate-400">
                {listSubtitle}
              </p>
            </div>
            {selectedIds.length > 0 && (
              <div className="flex items-center gap-2 rounded-lg bg-[#EFF6FF] px-3 py-1.5 text-[12px] font-semibold text-[#1D4ED8] dark:bg-blue-950/60 dark:text-blue-300">
                <span>{selectedIds.length} pesanan dipilih</span>
                <button
                  type="button"
                  onClick={() => setSelectedIds([])}
                  className="border-0 bg-transparent text-[12px] font-bold underline"
                >
                  Batal
                </button>
              </div>
            )}
          </div>

          {tableLoading ? (
            <div role="status" aria-label="Memuat daftar pesanan" className="animate-order-fade-up">
              <div className="hidden overflow-x-auto md:block">
                <table className="w-full min-w-[1050px] border-collapse text-left">
                  <thead className="bg-slate-50">
                    <tr>
                      {["w-3.5", "w-28", "w-24", "w-20", "w-24", "w-20", "w-16", "w-14"].map((width, i) => (
                        <th key={i} className="px-3 py-3.5 first:pl-5 last:pr-5">
                          <span className={`block h-3 ${width} rounded bg-slate-200/80 animate-order-shimmer`} />
                        </th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {Array.from({ length: 5 }, (_, row) => (
                      <tr key={row} className="border-t border-slate-100">
                        <td className="px-3 py-3.5 pl-5"><span className="block h-3.5 w-3.5 rounded bg-slate-200/80 animate-order-shimmer" /></td>
                        {["w-28", "w-24", "w-20", "w-24", "w-20", "w-16"].map((width, col) => (
                          <td key={col} className="px-3 py-3.5">
                            <span className={`block h-3 ${width} rounded bg-slate-200/80 animate-order-shimmer`} />
                            {(col === 0 || col === 4) && <span className="mt-2 block h-2.5 w-16 rounded bg-slate-100 animate-order-shimmer" />}
                          </td>
                        ))}
                        <td className="py-3.5 pl-3 pr-5"><span className="block h-6 w-14 rounded bg-slate-200/80 animate-order-shimmer" /></td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
              <div className="divide-y divide-slate-100 md:hidden">
                {Array.from({ length: 5 }, (_, row) => (
                  <div key={row} className="flex items-start justify-between gap-3 px-4 py-3.5">
                    <div className="flex min-w-0 flex-1 items-start gap-3">
                      <span className="mt-1 block h-3.5 w-3.5 shrink-0 rounded bg-slate-200/80 animate-order-shimmer" />
                      <div className="flex-1 space-y-2">
                        <span className="block h-3.5 w-32 rounded bg-slate-200/80 animate-order-shimmer" />
                        <span className="block h-3 w-24 rounded bg-slate-100 animate-order-shimmer" />
                        <span className="block h-3 w-40 max-w-full rounded bg-slate-100 animate-order-shimmer" />
                      </div>
                    </div>
                    <span className="block h-6 w-14 shrink-0 rounded bg-slate-200/80 animate-order-shimmer" />
                  </div>
                ))}
              </div>
            </div>
          ) : paginatedOrders.length === 0 ? (
            <div className="flex flex-col items-center justify-center gap-2.5 px-5 py-12 text-center">
              <Package size={32} className="text-[#94A3B8]" aria-hidden="true" />
              <p className="m-0 font-display text-[15px] font-bold text-[#0F172A] dark:text-white">
                Tidak ada pesanan yang cocok
              </p>
              <p className="m-0 max-w-md text-[13px] text-[#64748B] dark:text-slate-400">
                Coba ubah kata kunci pencarian atau filter status untuk melihat pesanan lain.
              </p>
              <div className="mt-1 flex flex-wrap justify-center gap-2">
                <button
                  type="button"
                  onClick={resetAllFilters}
                  className="min-h-[40px] rounded-xl border border-[#CBD5E1] bg-white px-4 text-[12.5px] font-semibold text-[#0F172A] hover:bg-slate-50 dark:border-slate-600 dark:bg-[#1B2C45] dark:text-white"
                >
                  Reset Filter
                </button>
                <button
                  type="button"
                  onClick={() => setCreateModalOpen(true)}
                  className="min-h-[40px] rounded-xl border-0 bg-[#2563EB] px-4 text-[12.5px] font-semibold text-white hover:bg-[#1D4ED8]"
                >
                  + Buat Pesanan
                </button>
              </div>
            </div>
          ) : (
            <>
              {/* Mobile card layout avoids cramped horizontal scrolling on phones */}
              <div className="flex flex-col divide-y divide-[#F1F5F9] md:hidden dark:divide-slate-700">
                {paginatedOrders.map((order) => {
                  const totals = getOrderTotals(order);
                  const statusMeta = ORDER_STATUS_META[order.status];
                  const qcMeta = QC_BADGE_META[order.qcStatus];
                  const isActive = activeOrderId === order.id;

                  return (
                    <article
                      key={order.id}
                      className={`flex flex-col gap-2.5 p-4 ${
                        isActive ? "border-l-4 border-l-[#2563EB] bg-[#EFF6FF]/40 dark:bg-blue-950/30" : ""
                      }`}
                    >
                      <div className="flex items-start justify-between gap-2">
                        <div className="min-w-0">
                          <button
                            type="button"
                            onClick={() => setActiveOrderId(order.id)}
                            className="border-0 bg-transparent p-0 text-left text-[13.5px] font-bold text-[#0F172A] hover:text-[#2563EB] dark:text-white"
                          >
                            #{order.orderNumber}
                          </button>
                          <div className="mt-0.5 flex flex-wrap items-center gap-1.5 text-[12px] text-[#475569] dark:text-slate-300">
                            <span className="font-semibold text-[#0F172A] dark:text-slate-100">
                              {order.customerName}
                            </span>
                            {order.isRepeatCustomer && (
                              <span className="text-[11px] text-[#64748B] dark:text-slate-400">
                                · Repeat
                              </span>
                            )}
                          </div>
                        </div>
                        <span className={`shrink-0 rounded-full px-2.5 py-0.5 text-[11px] font-semibold ${qcMeta.className}`}>
                          {qcMeta.label}
                        </span>
                      </div>

                      <div className="flex flex-wrap items-center justify-between gap-2 text-[12px] text-[#475569] dark:text-slate-300">
                        <span>{order.dateLabel}</span>
                        <span className="font-semibold text-[#0F172A] dark:text-white">
                          {totals.totalQty} Item · {formatRupiah(totals.itemNetTotal)}
                        </span>
                      </div>

                      <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
                        <div className="flex flex-wrap items-center gap-1.5">
                          <span className={`rounded-full px-2.5 py-0.5 text-[11px] font-semibold ${statusMeta.badgeClass}`}>
                            {statusMeta.label}
                          </span>
                          <span className="text-[11.5px] text-[#64748B] dark:text-slate-400">
                            {order.paymentMethod}
                          </span>
                          {order.aiFlag && (
                            <span
                              className={`rounded-full px-2 py-0.5 text-[11px] font-semibold ${
                                order.aiFlag === "QC Fail Hold"
                                  ? "bg-[#FFF1F2] text-[#BE123C] dark:bg-rose-950/60 dark:text-rose-300"
                                  : "bg-[#FEF3C7] text-[#92400E] dark:bg-amber-950/60 dark:text-amber-300"
                              }`}
                            >
                              {order.aiFlag}
                            </span>
                          )}
                        </div>
                        <button
                          type="button"
                          onClick={() => setActiveOrderId(order.id)}
                          className="min-h-[40px] rounded-lg border border-[#CBD5E1] bg-white px-4 text-[12.5px] font-semibold text-[#0F172A] hover:border-[#2563EB] hover:text-[#2563EB] active:scale-[0.97] dark:border-slate-600 dark:bg-[#1B2C45] dark:text-white"
                        >
                          Detail
                        </button>
                      </div>
                    </article>
                  );
                })}
              </div>

              {/* Tablet & desktop full table */}
              <div className="hidden overflow-x-auto md:block">
                <table className="w-full min-w-[780px] border-collapse text-left">
                  <thead>
                    <tr className="border-b border-[#F1F5F9] text-[12px] font-semibold text-[#475569] dark:border-slate-700 dark:text-slate-300">
                      <th className="w-11 py-3 pl-5 pr-2">
                        <input
                          type="checkbox"
                          checked={allVisibleSelected}
                          onChange={toggleSelectAll}
                          aria-label="Pilih semua pesanan di halaman ini"
                          className="h-4 w-4 rounded border-[#CBD5E1] accent-[#2563EB]"
                        />
                      </th>
                      <th className="px-3 py-3">No. Pesanan</th>
                      <th className="px-3 py-3">Pelanggan</th>
                      <th className="px-3 py-3">Tanggal</th>
                      <th className="px-3 py-3">Total &amp; Nominal</th>
                      <th className="px-3 py-3">Status &amp; Metode Bayar</th>
                      <th className="px-3 py-3">Status QC</th>
                      <th className="py-3 pl-3 pr-5">Aksi / Flag AI</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-[#F1F5F9] text-[13px] dark:divide-slate-700/80">
                    {paginatedOrders.map((order) => {
                      const totals = getOrderTotals(order);
                      const statusMeta = ORDER_STATUS_META[order.status];
                      const qcMeta = QC_BADGE_META[order.qcStatus];
                      const isSelected = selectedIds.includes(order.id);
                      const isActive = activeOrderId === order.id;

                      return (
                        <tr
                          key={order.id}
                          ref={(el) => {
                            rowRefs.current[order.id] = el;
                          }}
                          className={`transition-colors hover:bg-[#F8FAFC] dark:hover:bg-slate-800/50 ${
                            isActive
                              ? "bg-[#EFF6FF]/60 dark:bg-blue-950/30"
                              : isSelected
                                ? "bg-[#F8FAFC] dark:bg-slate-800/40"
                                : ""
                          }`}
                        >
                          <td className="py-3.5 pl-5 pr-2 align-middle">
                            <input
                              type="checkbox"
                              checked={isSelected}
                              onChange={() => toggleRowSelection(order.id)}
                              aria-label={`Pilih pesanan ${order.orderNumber}`}
                              className="h-4 w-4 rounded border-[#CBD5E1] accent-[#2563EB]"
                            />
                          </td>
                          <td className="px-3 py-3.5 align-middle whitespace-nowrap">
                            <button
                              type="button"
                              onClick={() => setActiveOrderId(order.id)}
                              className="border-0 bg-transparent p-0 text-left font-bold text-[#0F172A] hover:text-[#2563EB] dark:text-white dark:hover:text-blue-300"
                            >
                              #{order.orderNumber}
                            </button>
                            {order.isStuck && (
                              <div className="text-[11px] font-semibold text-[#C2410C] dark:text-amber-400">
                                Stuck
                              </div>
                            )}
                          </td>
                          <td className="px-3 py-3.5 align-middle">
                            <div className="font-semibold text-[#0F172A] dark:text-slate-100">
                              {order.customerName}
                            </div>
                            {order.isRepeatCustomer && (
                              <div className="text-[11px] text-[#64748B] dark:text-slate-400">
                                Repeat Customer
                              </div>
                            )}
                          </td>
                          <td className="px-3 py-3.5 align-middle whitespace-nowrap text-[12.5px] text-[#475569] dark:text-slate-300">
                            {order.dateLabel}
                          </td>
                          <td className="px-3 py-3.5 align-middle whitespace-nowrap font-semibold text-[#0F172A] dark:text-white">
                            {totals.totalQty} Item · {formatRupiah(totals.itemNetTotal)}
                          </td>
                          <td className="px-3 py-3.5 align-middle">
                            <div className="flex flex-col items-start gap-0.5">
                              <span
                                className={`rounded-full px-2.5 py-0.5 text-[11px] font-semibold whitespace-nowrap ${statusMeta.badgeClass}`}
                              >
                                {statusMeta.label}
                              </span>
                              <span className="pl-1 text-[11.5px] text-[#64748B] dark:text-slate-400">
                                {order.paymentMethod}
                              </span>
                            </div>
                          </td>
                          <td className="px-3 py-3.5 align-middle whitespace-nowrap">
                            <span
                              className={`inline-flex rounded-full px-2.5 py-0.5 text-[11px] font-semibold ${qcMeta.className}`}
                            >
                              {qcMeta.label}
                            </span>
                          </td>
                          <td className="py-3.5 pl-3 pr-5 align-middle whitespace-nowrap">
                            <div className="flex items-center gap-2">
                              <button
                                type="button"
                                onClick={() => setActiveOrderId(order.id)}
                                className="min-h-[34px] rounded-lg border border-[#CBD5E1] bg-white px-3 text-[12px] font-semibold text-[#0F172A] hover:border-[#2563EB] hover:text-[#2563EB] active:scale-[0.97] dark:border-slate-600 dark:bg-[#1B2C45] dark:text-white"
                              >
                                Detail
                              </button>
                              {order.aiFlag && (
                                <span
                                  className={`rounded-full px-2.5 py-1 text-[11px] font-semibold whitespace-nowrap ${
                                    order.aiFlag === "QC Fail Hold"
                                      ? "bg-[#FFF1F2] text-[#BE123C] dark:bg-rose-950/60 dark:text-rose-300"
                                      : "bg-[#FEF3C7] text-[#92400E] dark:bg-amber-950/60 dark:text-amber-300"
                                  }`}
                                >
                                  {order.aiFlag}
                                </span>
                              )}
                            </div>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            </>
          )}

          <footer className="flex flex-wrap items-center justify-between gap-3 border-t border-[#F1F5F9] px-5 py-3 text-[12.5px] text-[#475569] dark:border-slate-700 dark:text-slate-300">
            <span>
              Menampilkan{" "}
              {filteredOrders.length === 0
                ? "0"
                : `${(currentPage - 1) * pageSize + 1}-${Math.min(
                    (currentPage - 1) * pageSize + paginatedOrders.length,
                    displayingTotal,
                  )}`}{" "}
              dari {displayingTotal} pesanan
            </span>

            <div className="flex items-center gap-1.5">
              <button
                type="button"
                disabled={currentPage <= 1}
                onClick={() => setCurrentPage((prev) => Math.max(1, prev - 1))}
                className="inline-flex min-h-[36px] items-center gap-0.5 rounded-lg border-0 bg-transparent px-2 text-[12.5px] font-medium text-[#475569] hover:bg-slate-100 disabled:opacity-45 dark:text-slate-300 dark:hover:bg-slate-800"
              >
                <ChevronLeft size={14} aria-hidden="true" />
                <span>Prev</span>
              </button>

              {Array.from({ length: totalPages }, (_, index) => {
                const pageNum = index + 1;
                const active = pageNum === currentPage;
                return (
                  <button
                    key={pageNum}
                    type="button"
                    aria-current={active ? "page" : undefined}
                    onClick={() => setCurrentPage(pageNum)}
                    className={`grid h-9 w-9 place-items-center rounded-lg text-[12.5px] font-semibold ${
                      active
                        ? "border border-[#CBD5E1] bg-white text-[#0F172A] shadow-sm dark:border-blue-500 dark:bg-[#1B2C45] dark:text-white"
                        : "border-0 bg-transparent text-[#475569] hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800"
                    }`}
                  >
                    {pageNum}
                  </button>
                );
              })}

              <button
                type="button"
                disabled={currentPage >= totalPages}
                onClick={() => setCurrentPage((prev) => Math.min(totalPages, prev + 1))}
                className="inline-flex min-h-[36px] items-center gap-0.5 rounded-lg border-0 bg-transparent px-2 text-[12.5px] font-medium text-[#475569] hover:bg-slate-100 disabled:opacity-45 dark:text-slate-300 dark:hover:bg-slate-800"
              >
                <span>Next</span>
                <ChevronRight size={14} aria-hidden="true" />
              </button>
            </div>
          </footer>
        </section>

        <p className="m-0 text-right text-[11.5px] text-[#64748B] dark:text-slate-400">
          Menampilkan data contoh lokal sementara endpoint pesanan Rust belum tersedia.
        </p>
      </div>

      {toast && (
        <div
          data-tw-reset
          role="status"
          aria-live="polite"
          className={`fixed bottom-20 left-1/2 z-[60] -translate-x-1/2 rounded-xl border px-4 py-2.5 text-[13px] font-semibold shadow-lg ${
            toast.tone === "success"
              ? "border-emerald-200 bg-[#DCFCE7] text-[#15803D]"
              : toast.tone === "warn"
                ? "border-amber-200 bg-[#FEF3C7] text-[#92400E]"
                : "border-blue-200 bg-[#EFF6FF] text-[#1D4ED8]"
          }`}
        >
          {toast.message}
        </div>
      )}

      <OrderReceiptDrawer
        order={activeOrder}
        anchorRowEl={activeOrder ? rowRefs.current[activeOrder.id] ?? null : null}
        onClose={() => setActiveOrderId(null)}
        onPackOrder={handlePackOrder}
        onPrintLabel={handlePrintLabel}
        onHoldOrder={handleHoldOrder}
        onRequestRecheck={handleRequestRecheck}
      />

      <CreateOrderModal
        open={createModalOpen}
        onClose={() => setCreateModalOpen(false)}
        onCreateOrder={handleCreateOrder}
      />

      <AssistantWidget />
    </>
  );
}
