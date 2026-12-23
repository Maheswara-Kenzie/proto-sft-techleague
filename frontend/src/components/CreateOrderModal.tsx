import { useEffect, useMemo, useState } from "react";
import { createPortal } from "react-dom";
import {
  ArrowLeft,
  ArrowRight,
  Banknote,
  Box,
  Check,
  Landmark,
  Minus,
  Phone,
  Plus,
  QrCode,
  Search,
  Shirt,
  ShoppingBag,
  Trash2,
  User,
  X,
} from "lucide-react";
import {
  formatRupiah,
  type OrderItem,
  type OrderRecord,
  type PaymentMethod,
} from "./OrderReceiptDrawer";

interface CatalogProduct {
  id: string;
  sku: string;
  name: string;
  price: number;
  defaultDiscount: number;
  stock: number;
  icon: "shirt" | "box";
}

const CATALOG_PRODUCTS: CatalogProduct[] = [
  {
    id: "prod-kemeja-linen",
    sku: "KML-NVY-L",
    name: "Kemeja Oversize Linen Navy",
    price: 185000,
    defaultDiscount: 15000,
    stock: 24,
    icon: "shirt",
  },
  {
    id: "prod-chino-cream",
    sku: "CHN-CRM-L",
    name: "Celana Chino Cream Size L",
    price: 175000,
    defaultDiscount: 0,
    stock: 18,
    icon: "box",
  },
  {
    id: "prod-kaos-hitam",
    sku: "KOS-HTM-M",
    name: "Kaos Polos Cotton Combed Hitam",
    price: 85000,
    defaultDiscount: 0,
    stock: 42,
    icon: "shirt",
  },
  {
    id: "prod-jaket-denim",
    sku: "JKT-DNM-M",
    name: "Jaket Denim Indigo Size M",
    price: 295000,
    defaultDiscount: 20000,
    stock: 9,
    icon: "shirt",
  },
  {
    id: "prod-totebag-kanvas",
    sku: "TBG-KNV-01",
    name: "Totebag Kanvas Natural Tebal",
    price: 65000,
    defaultDiscount: 5000,
    stock: 31,
    icon: "box",
  },
];

interface CourierOption {
  id: string;
  label: string;
  fee: number;
}

const COURIER_OPTIONS: CourierOption[] = [
  { id: "reguler", label: "Reguler (JNE / J&T)", fee: 12000 },
  { id: "express", label: "Express (SiCepat BEST)", fee: 22000 },
  { id: "instant", label: "Instant (GoSend / Grab)", fee: 35000 },
  { id: "pickup", label: "Ambil di Toko", fee: 0 },
];

const PAYMENT_OPTIONS: Array<{
  value: PaymentMethod;
  title: string;
  desc: string;
  Icon: typeof QrCode;
}> = [
  {
    value: "QRIS",
    title: "QRIS",
    desc: "Konfirmasi instan",
    Icon: QrCode,
  },
  {
    value: "Transfer Bank",
    title: "Transfer Bank",
    desc: "BCA / Mandiri / BRI",
    Icon: Landmark,
  },
  {
    value: "COD",
    title: "COD",
    desc: "Bayar di tempat",
    Icon: Banknote,
  },
];

interface SelectedCartItem extends CatalogProduct {
  qty: number;
  discount: number;
}

type WizardStep = 1 | 2 | 3;

interface CreateOrderModalProps {
  open: boolean;
  onClose: () => void;
  onCreateOrder: (newOrder: OrderRecord, options: { sendWa: boolean; queueQc: boolean }) => void;
}

const STEP_META: Record<WizardStep, { label: string; subtitle: string }> = {
  1: {
    label: "1. Info Pelanggan",
    subtitle: "Lengkapi data pelanggan dan produk untuk membuat pesanan.",
  },
  2: {
    label: "2. Pilih Produk",
    subtitle: "Pilih produk dan tentukan jumlah barang untuk pesanan ini.",
  },
  3: {
    label: "3. Pembayaran",
    subtitle: "Pilih metode pembayaran dan periksa ringkasan pesanan sebelum disimpan.",
  },
};

export default function CreateOrderModal({
  open,
  onClose,
  onCreateOrder,
}: CreateOrderModalProps) {
  const [step, setStep] = useState<WizardStep>(1);
  const [customerName, setCustomerName] = useState("");
  const [phone, setPhone] = useState("");
  const [address, setAddress] = useState("");
  const [note, setNote] = useState("");
  const [isRepeatCustomer, setIsRepeatCustomer] = useState(false);
  const [stepError, setStepError] = useState("");

  const [searchQuery, setSearchQuery] = useState("");
  const [showCatalogPicker, setShowCatalogPicker] = useState(false);
  const [selectedItems, setSelectedItems] = useState<SelectedCartItem[]>([
    { ...CATALOG_PRODUCTS[0], qty: 1, discount: CATALOG_PRODUCTS[0].defaultDiscount },
    { ...CATALOG_PRODUCTS[1], qty: 1, discount: CATALOG_PRODUCTS[1].defaultDiscount },
  ]);

  const [paymentMethod, setPaymentMethod] = useState<PaymentMethod>("QRIS");
  const [courierId, setCourierId] = useState(COURIER_OPTIONS[0].id);
  const [sendWaInvoice, setSendWaInvoice] = useState(true);
  const [sendToQcQueue, setSendToQcQueue] = useState(true);

  useEffect(() => {
    if (!open) return;
    setStep(1);
    setStepError("");
    setSearchQuery("");
    setShowCatalogPicker(false);
    setCustomerName("");
    setPhone("");
    setAddress("");
    setNote("");
    setIsRepeatCustomer(false);
    setPaymentMethod("QRIS");
    setCourierId(COURIER_OPTIONS[0].id);
    setSendWaInvoice(true);
    setSendToQcQueue(true);
    setSelectedItems([
      { ...CATALOG_PRODUCTS[0], qty: 1, discount: CATALOG_PRODUCTS[0].defaultDiscount },
      { ...CATALOG_PRODUCTS[1], qty: 1, discount: CATALOG_PRODUCTS[1].defaultDiscount },
    ]);
  }, [open]);

  useEffect(() => {
    if (!open) return;
    function onKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") onClose();
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, onClose]);

  const filteredCatalog = useMemo(() => {
    const q = searchQuery.trim().toLocaleLowerCase("id-ID");
    if (!q) return CATALOG_PRODUCTS;
    return CATALOG_PRODUCTS.filter(
      (prod) =>
        prod.name.toLocaleLowerCase("id-ID").includes(q) ||
        prod.sku.toLocaleLowerCase("id-ID").includes(q),
    );
  }, [searchQuery]);

  const selectedCourier =
    COURIER_OPTIONS.find((item) => item.id === courierId) ?? COURIER_OPTIONS[0];

  const totals = useMemo(() => {
    const totalQty = selectedItems.reduce((sum, item) => sum + item.qty, 0);
    const grossSubtotal = selectedItems.reduce(
      (sum, item) => sum + item.price * item.qty,
      0,
    );
    const totalDiscount = selectedItems.reduce(
      (sum, item) => sum + item.discount * item.qty,
      0,
    );
    const netSubtotal = Math.max(0, grossSubtotal - totalDiscount);
    const grandTotal = netSubtotal + selectedCourier.fee;
    return { totalQty, grossSubtotal, totalDiscount, netSubtotal, grandTotal };
  }, [selectedItems, selectedCourier.fee]);

  if (!open) return null;

  function addCatalogProduct(prod: CatalogProduct) {
    setSelectedItems((prev) => {
      const existing = prev.find((item) => item.id === prod.id);
      if (existing) {
        return prev.map((item) =>
          item.id === prod.id
            ? { ...item, qty: Math.min(item.stock, item.qty + 1) }
            : item,
        );
      }
      return [...prev, { ...prod, qty: 1, discount: prod.defaultDiscount }];
    });
    setStepError("");
    setShowCatalogPicker(false);
  }

  function updateQty(prodId: string, delta: number) {
    setSelectedItems((prev) =>
      prev.map((item) => {
        if (item.id !== prodId) return item;
        const nextQty = Math.max(1, Math.min(item.stock, item.qty + delta));
        return { ...item, qty: nextQty };
      }),
    );
  }

  function removeItem(prodId: string) {
    setSelectedItems((prev) => prev.filter((item) => item.id !== prodId));
  }

  function goToStep2() {
    if (!customerName.trim()) {
      setStepError("Nama pelanggan wajib diisi.");
      return;
    }
    if (!phone.trim() || phone.trim().length < 8) {
      setStepError("Masukkan nomor WhatsApp yang valid (minimal 8 digit).");
      return;
    }
    if (!address.trim()) {
      setStepError("Alamat pengiriman wajib diisi.");
      return;
    }
    setStepError("");
    setStep(2);
  }

  function goToStep3() {
    if (selectedItems.length === 0) {
      setStepError("Pilih minimal 1 produk sebelum melanjutkan ke pembayaran.");
      return;
    }
    setStepError("");
    setStep(3);
  }

  function handleSubmit() {
    const now = new Date();
    const randomSuffix = String(Math.floor(20 + Math.random() * 79));
    const orderNumber = `ORD-20261223-${randomSuffix}`;
    const cityGuess = address.split(",").slice(-1)[0]?.trim() || "Jakarta";
    const items: OrderItem[] = selectedItems.map((item) => ({
      id: `${orderNumber}-${item.sku}`,
      sku: item.sku,
      name: item.name,
      price: item.price,
      discount: item.discount,
      qty: item.qty,
      qcStatus: sendToQcQueue ? "Recheck" : "Pass",
    }));

    const timeText = new Intl.DateTimeFormat("id-ID", {
      hour: "2-digit",
      minute: "2-digit",
    }).format(now);

    const newOrder: OrderRecord = {
      id: `ord-${Date.now()}`,
      orderNumber,
      isStuck: false,
      customerName: customerName.trim(),
      isRepeatCustomer,
      phone: phone.trim(),
      city: cityGuess,
      address: address.trim(),
      dateLabel: `23 Des 2026, ${timeText}`,
      receiptDateLabel: `23/12/2026 ${timeText} WIB`,
      isoDate: "2026-12-23",
      status: paymentMethod === "Transfer Bank" ? "belum_bayar" : "perlu_dikemas",
      paymentMethod,
      qcStatus: sendToQcQueue ? "Recheck" : "Pass",
      qcVerifier: sendToQcQueue ? "Menunggu SPV QC" : "Verified by Admin",
      qcNote: sendToQcQueue
        ? "Masuk antrean Inspeksi QC otomatis saat pesanan dibuat."
        : "Stok sudah terverifikasi sebelum dikemas.",
      qcHistory: [
        {
          time: `23 Des 2026, ${timeText}`,
          actor: "Mey (Admin)",
          status: sendToQcQueue ? "Recheck" : "Pass",
          note: sendToQcQueue
            ? "Pesanan baru ditambahkan ke antrean Inspeksi QC."
            : "Pesanan dibuat dengan status stok siap kemas.",
        },
      ],
      aiFlag: null,
      note: note.trim(),
      shippingFee: selectedCourier.fee,
      courierLabel: selectedCourier.label,
      items,
    };

    onCreateOrder(newOrder, {
      sendWa: sendWaInvoice,
      queueQc: sendToQcQueue,
    });
    onClose();
  }

  return createPortal(
    <div
      data-tw-reset
      className="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-5 font-ui"
      role="dialog"
      aria-modal="true"
      aria-labelledby="create-order-title"
    >
      <div
        className="fixed inset-0 animate-overlay-fade-in"
        style={{ backgroundColor: "rgba(15, 23, 42, 0.42)", backdropFilter: "blur(2px)" }}
        onClick={onClose}
        aria-hidden="true"
      />

      <div className="relative z-10 flex max-h-[92dvh] w-full max-w-[660px] flex-col overflow-hidden rounded-2xl border border-[#E2E8F0] bg-white shadow-[0_24px_64px_rgba(15,23,42,0.28)] animate-modal-pop-in dark:border-slate-700 dark:bg-[#15243A] dark:text-slate-100">
        <header className="flex items-start justify-between gap-3 px-5 pt-5 pb-3 sm:px-6">
          <div className="min-w-0">
            <div className="flex items-center gap-2.5">
              <span className="grid h-8 w-8 shrink-0 place-items-center rounded-lg bg-[#EFF6FF] text-[#2563EB] dark:bg-blue-950/60 dark:text-blue-300">
                <ShoppingBag size={18} aria-hidden="true" />
              </span>
              <h2
                id="create-order-title"
                className="m-0 font-display text-[20px] font-bold tracking-tight text-[#0F172A] dark:text-white"
              >
                Buat Pesanan Baru
              </h2>
            </div>
            <p className="m-0 mt-1 text-[13px] text-[#64748B] dark:text-slate-400">
              {STEP_META[step].subtitle}
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Tutup modal buat pesanan"
            className="grid h-11 w-11 shrink-0 place-items-center rounded-lg border-0 bg-transparent text-[#64748B] hover:bg-slate-100 hover:text-[#0F172A] dark:hover:bg-slate-800 dark:hover:text-white"
          >
            <X size={18} aria-hidden="true" />
          </button>
        </header>

        <div className="border-b border-[#E2E8F0] px-5 pb-4 pt-1 sm:px-6 dark:border-slate-700">
          <ol className="m-0 flex list-none items-center justify-between gap-2 p-0">
            {([1, 2, 3] as WizardStep[]).map((num, idx) => {
              const isCompleted = step > num;
              const isActive = step === num;
              return (
                <li
                  key={num}
                  className={`flex items-center ${idx < 2 ? "flex-1" : "shrink-0"}`}
                >
                  <button
                    type="button"
                    onClick={() => {
                      if (num < step) {
                        setStepError("");
                        setStep(num);
                      }
                    }}
                    disabled={num > step}
                    className="flex shrink-0 items-center gap-2 border-0 bg-transparent p-0 text-left disabled:cursor-default"
                  >
                    <span
                      className={`grid h-7 w-7 shrink-0 place-items-center rounded-full text-[12px] font-bold transition-colors ${
                        isCompleted || isActive
                          ? "bg-[#2563EB] text-white"
                          : "bg-[#E2E8F0] text-[#475569] dark:bg-slate-700 dark:text-slate-300"
                      }`}
                    >
                      {isCompleted ? <Check size={14} strokeWidth={3} /> : num}
                    </span>
                    <span
                      className={`hidden sm:inline text-[12.5px] whitespace-nowrap ${
                        isActive
                          ? "font-bold text-[#2563EB] dark:text-blue-400"
                          : isCompleted
                            ? "font-semibold text-[#0F172A] dark:text-slate-200"
                            : "font-medium text-[#64748B] dark:text-slate-400"
                      }`}
                    >
                      {STEP_META[num].label}
                    </span>
                  </button>
                  {idx < 2 && (
                    <span
                      className={`mx-2.5 h-0 flex-1 border-t-2 border-dashed ${
                        step > num
                          ? "border-[#2563EB]/60"
                          : "border-[#CBD5E1] dark:border-slate-600"
                      }`}
                      aria-hidden="true"
                    />
                  )}
                </li>
              );
            })}
          </ol>
        </div>

        <div className="flex-1 overflow-y-auto px-5 py-4 sm:px-6">
          {stepError && (
            <div
              role="alert"
              className="mb-3.5 rounded-xl border border-rose-200 bg-[#FFF1F2] px-3.5 py-2.5 text-[12.5px] font-medium text-[#BE123C] dark:border-rose-800 dark:bg-rose-950/50 dark:text-rose-200"
            >
              {stepError}
            </div>
          )}

          {step === 1 && (
            <div className="flex flex-col gap-3.5">
              <div>
                <label
                  htmlFor="order-customer-name"
                  className="mb-1.5 block text-[13px] font-bold text-[#0F172A] dark:text-slate-100"
                >
                  Nama Pelanggan <span className="text-[#BE123C]">*</span>
                </label>
                <div className="flex h-11 items-center gap-2.5 rounded-xl border border-[#CBD5E1] bg-white px-3 focus-within:border-[#2563EB] focus-within:ring-2 focus-within:ring-[#2563EB]/15 dark:border-slate-600 dark:bg-[#1B2C45]">
                  <User size={16} className="shrink-0 text-[#64748B]" aria-hidden="true" />
                  <input
                    id="order-customer-name"
                    type="text"
                    value={customerName}
                    onChange={(event) => {
                      setCustomerName(event.target.value);
                      setStepError("");
                    }}
                    placeholder="Masukkan nama pelanggan"
                    className="w-full border-0 bg-transparent text-[13.5px] text-[#0F172A] outline-none placeholder:text-[#94A3B8] dark:text-white"
                  />
                </div>
              </div>

              <div>
                <label
                  htmlFor="order-customer-phone"
                  className="mb-1.5 block text-[13px] font-bold text-[#0F172A] dark:text-slate-100"
                >
                  No. WhatsApp <span className="text-[#BE123C]">*</span>
                </label>
                <div className="flex h-11 items-center gap-2.5 rounded-xl border border-[#CBD5E1] bg-white px-3 focus-within:border-[#2563EB] focus-within:ring-2 focus-within:ring-[#2563EB]/15 dark:border-slate-600 dark:bg-[#1B2C45]">
                  <Phone size={16} className="shrink-0 text-[#64748B]" aria-hidden="true" />
                  <input
                    id="order-customer-phone"
                    type="tel"
                    value={phone}
                    onChange={(event) => {
                      setPhone(event.target.value);
                      setStepError("");
                    }}
                    placeholder="+62 812... (contoh: 08123456789)"
                    className="w-full border-0 bg-transparent text-[13.5px] text-[#0F172A] outline-none placeholder:text-[#94A3B8] dark:text-white"
                  />
                </div>
              </div>

              <div>
                <label
                  htmlFor="order-customer-address"
                  className="mb-1.5 block text-[13px] font-bold text-[#0F172A] dark:text-slate-100"
                >
                  Alamat Pengiriman <span className="text-[#BE123C]">*</span>
                </label>
                <textarea
                  id="order-customer-address"
                  rows={2}
                  value={address}
                  onChange={(event) => {
                    setAddress(event.target.value);
                    setStepError("");
                  }}
                  placeholder="Masukkan alamat pengiriman lengkap (jalan, nomor, kota, kode pos)"
                  className="w-full resize-none rounded-xl border border-[#CBD5E1] bg-white px-3.5 py-2.5 font-ui text-[13.5px] text-[#0F172A] outline-none placeholder:text-[#94A3B8] focus:border-[#2563EB] focus:ring-2 focus:ring-[#2563EB]/15 dark:border-slate-600 dark:bg-[#1B2C45] dark:text-white"
                />
              </div>

              <div>
                <label
                  htmlFor="order-customer-note"
                  className="mb-1.5 block text-[13px] font-bold text-[#0F172A] dark:text-slate-100"
                >
                  Catatan Pesanan (Opsional)
                </label>
                <input
                  id="order-customer-note"
                  type="text"
                  value={note}
                  onChange={(event) => setNote(event.target.value)}
                  placeholder="Contoh: Packing bubble wrap tebal, untuk kado"
                  className="h-11 w-full rounded-xl border border-[#CBD5E1] bg-white px-3.5 text-[13.5px] text-[#0F172A] outline-none placeholder:text-[#94A3B8] focus:border-[#2563EB] focus:ring-2 focus:ring-[#2563EB]/15 dark:border-slate-600 dark:bg-[#1B2C45] dark:text-white"
                />
              </div>

              <label className="mt-1 inline-flex w-fit items-center gap-2.5 text-[13px] font-medium text-[#0F172A] dark:text-slate-200">
                <input
                  type="checkbox"
                  checked={isRepeatCustomer}
                  onChange={(event) => setIsRepeatCustomer(event.target.checked)}
                  className="h-4 w-4 rounded border-[#CBD5E1] accent-[#2563EB]"
                />
                <span>Tandai sebagai Repeat Customer</span>
              </label>
            </div>
          )}

          {step === 2 && (
            <div className="flex flex-col gap-3.5">
              <div className="flex items-center gap-2">
                <div className="flex h-10 flex-1 items-center gap-2 rounded-xl border border-[#CBD5E1] bg-white px-3 focus-within:border-[#2563EB] focus-within:ring-2 focus-within:ring-[#2563EB]/15 dark:border-slate-600 dark:bg-[#1B2C45]">
                  <Search size={16} className="shrink-0 text-[#64748B]" aria-hidden="true" />
                  <input
                    type="text"
                    value={searchQuery}
                    onFocus={() => setShowCatalogPicker(true)}
                    onChange={(event) => {
                      setSearchQuery(event.target.value);
                      setShowCatalogPicker(true);
                    }}
                    placeholder="Cari nama produk, SKU, atau barcode..."
                    aria-label="Cari produk atau SKU"
                    className="w-full border-0 bg-transparent text-[13px] text-[#0F172A] outline-none placeholder:text-[#94A3B8] dark:text-white"
                  />
                </div>
                <button
                  type="button"
                  onClick={() => setShowCatalogPicker((prev) => !prev)}
                  className="h-10 shrink-0 rounded-xl border border-[#CBD5E1] bg-white px-4 text-[13px] font-semibold text-[#0F172A] hover:bg-slate-50 active:scale-[0.97] dark:border-slate-600 dark:bg-[#1B2C45] dark:text-white"
                >
                  + Cari
                </button>
              </div>

              {showCatalogPicker && (
                <div className="rounded-xl border border-[#BFDBFE] bg-[#F8FAFC] p-2.5 dark:border-blue-900 dark:bg-[#0E1728]">
                  <div className="mb-2 flex items-center justify-between px-1">
                    <span className="text-[11.5px] font-semibold text-[#475569] dark:text-slate-300">
                      Katalog Produk Terverifikasi QC
                    </span>
                    <button
                      type="button"
                      onClick={() => setShowCatalogPicker(false)}
                      className="border-0 bg-transparent text-[11.5px] font-semibold text-[#2563EB]"
                    >
                      Tutup
                    </button>
                  </div>
                  <ul className="m-0 flex max-h-40 list-none flex-col gap-1 overflow-y-auto p-0">
                    {filteredCatalog.length === 0 ? (
                      <li className="px-2 py-3 text-center text-[12px] text-[#64748B]">
                        Produk tidak ditemukan.
                      </li>
                    ) : (
                      filteredCatalog.map((prod) => (
                        <li key={prod.id}>
                          <button
                            type="button"
                            onClick={() => addCatalogProduct(prod)}
                            className="flex w-full items-center justify-between gap-2 rounded-lg border-0 bg-white px-3 py-2 text-left hover:bg-[#EFF6FF] dark:bg-[#15243A] dark:hover:bg-slate-800"
                          >
                            <div className="min-w-0">
                              <p className="m-0 truncate text-[12.5px] font-semibold text-[#0F172A] dark:text-white">
                                {prod.name}
                              </p>
                              <p className="m-0 text-[11px] text-[#64748B] dark:text-slate-400">
                                SKU: {prod.sku} · Stok: {prod.stock}
                              </p>
                            </div>
                            <span className="shrink-0 text-[12px] font-bold text-[#2563EB]">
                              + {formatRupiah(prod.price - prod.defaultDiscount)}
                            </span>
                          </button>
                        </li>
                      ))
                    )}
                  </ul>
                </div>
              )}

              <div className="flex items-center justify-between gap-2 pt-1">
                <span className="text-[13px] font-bold text-[#0F172A] dark:text-white">
                  Produk Terpilih ({totals.totalQty} Item)
                </span>
                <span className="text-[12px] font-medium text-[#64748B] dark:text-slate-400">
                  Stok Terverifikasi QC
                </span>
              </div>

              {selectedItems.length === 0 ? (
                <div className="rounded-xl border border-dashed border-[#CBD5E1] py-7 text-center text-[13px] text-[#64748B]">
                  Belum ada produk dipilih. Klik tombol di bawah untuk menambah produk.
                </div>
              ) : (
                <ul className="m-0 flex list-none flex-col divide-y divide-[#F1F5F9] rounded-xl border border-[#E2E8F0] bg-white p-0 dark:divide-slate-700 dark:border-slate-700 dark:bg-[#1B2C45]">
                  {selectedItems.map((item) => {
                    const lineNet = (item.price - item.discount) * item.qty;
                    const lineGross = item.price * item.qty;
                    return (
                      <li
                        key={item.id}
                        className="flex flex-wrap items-center justify-between gap-3 px-3.5 py-3"
                      >
                        <div className="flex min-w-0 flex-1 items-center gap-3">
                          <span
                            className={`grid h-9 w-9 shrink-0 place-items-center rounded-xl border ${
                              item.icon === "shirt"
                                ? "border-blue-100 bg-[#EFF6FF] text-[#334155] dark:border-blue-900 dark:bg-blue-950/60 dark:text-blue-200"
                                : "border-amber-100 bg-[#FEF6EB] text-[#92400E] dark:border-amber-900 dark:bg-amber-950/50 dark:text-amber-200"
                            }`}
                            aria-hidden="true"
                          >
                            {item.icon === "shirt" ? (
                              <Shirt size={17} />
                            ) : (
                              <Box size={17} />
                            )}
                          </span>
                          <div className="min-w-0">
                            <p className="m-0 truncate text-[13.5px] font-bold text-[#0F172A] dark:text-white">
                              {item.name}
                            </p>
                            <p className="m-0 text-[11.5px] text-[#64748B] dark:text-slate-400">
                              SKU: {item.sku} · Stok: {item.stock}
                              {item.discount > 0 && (
                                <span className="ml-1 font-semibold text-[#BE123C]">
                                  · Diskon {formatRupiah(item.discount * item.qty)}
                                </span>
                              )}
                            </p>
                          </div>
                        </div>

                        <div className="flex items-center gap-3">
                          <div className="flex h-10 items-center rounded-full border border-[#CBD5E1] bg-white px-1 dark:border-slate-600 dark:bg-[#15243A]">
                            <button
                              type="button"
                              onClick={() => updateQty(item.id, -1)}
                              aria-label={`Kurangi jumlah ${item.name}`}
                              className="grid h-8 w-8 place-items-center rounded-full border-0 bg-transparent text-[#475569] hover:bg-slate-100 dark:text-slate-200"
                            >
                              <Minus size={14} aria-hidden="true" />
                            </button>
                            <span className="w-7 text-center text-[13px] font-bold text-[#0F172A] dark:text-white">
                              {item.qty}
                            </span>
                            <button
                              type="button"
                              onClick={() => updateQty(item.id, 1)}
                              aria-label={`Tambah jumlah ${item.name}`}
                              className="grid h-8 w-8 place-items-center rounded-full border-0 bg-transparent text-[#475569] hover:bg-slate-100 dark:text-slate-200"
                            >
                              <Plus size={14} aria-hidden="true" />
                            </button>
                          </div>

                          <div className="min-w-[82px] text-right">
                            <p className="m-0 text-[13px] font-bold text-[#0F172A] dark:text-white">
                              {formatRupiah(lineNet)}
                            </p>
                            {item.discount > 0 && (
                              <p className="m-0 text-[11px] text-[#94A3B8] line-through">
                                {formatRupiah(lineGross)}
                              </p>
                            )}
                          </div>

                          <button
                            type="button"
                            onClick={() => removeItem(item.id)}
                            aria-label={`Hapus ${item.name}`}
                            className="grid h-10 w-10 place-items-center rounded-lg border-0 bg-transparent text-[#64748B] hover:bg-[#FFF1F2] hover:text-[#BE123C]"
                          >
                            <Trash2 size={15} aria-hidden="true" />
                          </button>
                        </div>
                      </li>
                    );
                  })}
                </ul>
              )}

              <button
                type="button"
                onClick={() => setShowCatalogPicker(true)}
                className="inline-flex min-h-[42px] w-fit items-center gap-1.5 rounded-lg border border-dashed border-[#2563EB]/50 bg-[#EFF6FF]/60 px-3.5 py-2 text-[12.5px] font-semibold text-[#2563EB] hover:bg-[#EFF6FF] dark:bg-blue-950/40 dark:text-blue-300"
              >
                <Plus size={14} aria-hidden="true" />
                <span>Tambah Produk Lain</span>
              </button>

              <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-[#E2E8F0] bg-[#F8FAFC] px-4 py-3 dark:border-slate-700 dark:bg-[#0E1728]">
                <span className="text-[13px] text-[#475569] dark:text-slate-300">
                  Subtotal Produk ({totals.totalQty} Item
                  {totals.totalDiscount > 0
                    ? ` · Diskon ${formatRupiah(totals.totalDiscount)}`
                    : ""}
                  )
                </span>
                <strong className="font-display text-[15px] font-extrabold text-[#0F172A] dark:text-white">
                  {formatRupiah(totals.netSubtotal)}
                </strong>
              </div>
            </div>
          )}

          {step === 3 && (
            <div className="flex flex-col gap-4">
              <div>
                <p className="m-0 mb-2 text-[13px] font-bold text-[#0F172A] dark:text-white">
                  Metode Pembayaran <span className="text-[#BE123C]">*</span>
                </p>
                <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
                  {PAYMENT_OPTIONS.map(({ value, title, desc, Icon }) => {
                    const active = paymentMethod === value;
                    return (
                      <button
                        key={value}
                        type="button"
                        onClick={() => setPaymentMethod(value)}
                        aria-pressed={active}
                        className={`relative flex flex-col items-start gap-1 rounded-xl p-3.5 text-left transition-colors ${
                          active
                            ? "border-2 border-[#2563EB] bg-[#EFF6FF]/45 dark:bg-blue-950/40"
                            : "border border-[#CBD5E1] bg-white hover:border-[#94A3B8] dark:border-slate-600 dark:bg-[#1B2C45]"
                        }`}
                      >
                        <div className="flex w-full items-center justify-between">
                          <Icon
                            size={18}
                            className={
                              active
                                ? "text-[#2563EB] dark:text-blue-400"
                                : "text-[#475569] dark:text-slate-300"
                            }
                            aria-hidden="true"
                          />
                          {active && (
                            <span
                              className="grid h-5 w-5 place-items-center rounded-full bg-[#2563EB] text-white"
                              aria-hidden="true"
                            >
                              <Check size={12} strokeWidth={3} />
                            </span>
                          )}
                        </div>
                        <span className="mt-1 text-[13.5px] font-bold text-[#0F172A] dark:text-white">
                          {title}
                        </span>
                        <span className="text-[11.5px] text-[#64748B] dark:text-slate-400">
                          {desc}
                        </span>
                      </button>
                    );
                  })}
                </div>
              </div>

              <div>
                <label
                  htmlFor="order-courier"
                  className="mb-1.5 block text-[13px] font-bold text-[#0F172A] dark:text-white"
                >
                  Kurir & Ongkos Kirim
                </label>
                <select
                  id="order-courier"
                  value={courierId}
                  onChange={(event) => setCourierId(event.target.value)}
                  className="h-11 w-full rounded-xl border border-[#CBD5E1] bg-white px-3.5 text-[13.5px] font-medium text-[#0F172A] outline-none focus:border-[#2563EB] focus:ring-2 focus:ring-[#2563EB]/15 dark:border-slate-600 dark:bg-[#1B2C45] dark:text-white"
                >
                  {COURIER_OPTIONS.map((option) => (
                    <option key={option.id} value={option.id}>
                      {option.label} - {formatRupiah(option.fee)}
                    </option>
                  ))}
                </select>
              </div>

              <div className="rounded-xl border border-[#E2E8F0] bg-[#F8FAFC] p-4 dark:border-slate-700 dark:bg-[#0E1728]">
                <div className="flex flex-col gap-2 text-[13px]">
                  <div className="flex items-center justify-between text-[#475569] dark:text-slate-300">
                    <span>Subtotal Produk ({totals.totalQty} Item)</span>
                    <span className="font-semibold text-[#0F172A] dark:text-white">
                      {formatRupiah(totals.grossSubtotal)}
                    </span>
                  </div>
                  <div className="flex items-center justify-between text-[#475569] dark:text-slate-300">
                    <span>Diskon Produk</span>
                    <span className="font-semibold text-[#BE123C]">
                      -{formatRupiah(totals.totalDiscount)}
                    </span>
                  </div>
                  <div className="flex items-center justify-between text-[#475569] dark:text-slate-300">
                    <span>Ongkos Kirim</span>
                    <span className="font-semibold text-[#0F172A] dark:text-white">
                      {formatRupiah(selectedCourier.fee)}
                    </span>
                  </div>
                  <div className="mt-1 flex items-center justify-between border-t border-[#E2E8F0] pt-2.5 dark:border-slate-700">
                    <span className="font-display text-[14.5px] font-bold text-[#0F172A] dark:text-white">
                      Total Akhir
                    </span>
                    <span className="font-display text-[17px] font-extrabold text-[#2563EB] dark:text-blue-400">
                      {formatRupiah(totals.grandTotal)}
                    </span>
                  </div>
                </div>
              </div>

              <div className="flex flex-col gap-2">
                <label className="inline-flex w-fit items-center gap-2.5 text-[12.5px] font-medium text-[#334155] dark:text-slate-200">
                  <input
                    type="checkbox"
                    checked={sendWaInvoice}
                    onChange={(event) => setSendWaInvoice(event.target.checked)}
                    className="h-4 w-4 rounded border-[#CBD5E1] accent-[#2563EB]"
                  />
                  <span>Kirim invoice otomatis ke WhatsApp pelanggan</span>
                </label>
                <label className="inline-flex w-fit items-center gap-2.5 text-[12.5px] font-medium text-[#334155] dark:text-slate-200">
                  <input
                    type="checkbox"
                    checked={sendToQcQueue}
                    onChange={(event) => setSendToQcQueue(event.target.checked)}
                    className="h-4 w-4 rounded border-[#CBD5E1] accent-[#2563EB]"
                  />
                  <span>Masukkan otomatis ke antrean Inspeksi QC</span>
                </label>
              </div>
            </div>
          )}
        </div>

        <footer className="flex flex-wrap items-center justify-between gap-2.5 border-t border-[#E2E8F0] bg-white px-5 py-3.5 sm:px-6 dark:border-slate-700 dark:bg-[#15243A]">
          <div>
            {step > 1 && (
              <button
                type="button"
                onClick={() => {
                  setStepError("");
                  setStep((prev) => (prev === 3 ? 2 : 1));
                }}
                className="inline-flex min-h-[42px] items-center gap-1.5 rounded-xl border border-[#CBD5E1] bg-white px-4 text-[13px] font-semibold text-[#0F172A] hover:bg-slate-50 active:scale-[0.97] dark:border-slate-600 dark:bg-[#1B2C45] dark:text-white"
              >
                <ArrowLeft size={15} aria-hidden="true" />
                <span>Kembali</span>
              </button>
            )}
          </div>

          <div className="flex items-center gap-2.5">
            <button
              type="button"
              onClick={onClose}
              className="min-h-[42px] rounded-xl border border-[#CBD5E1] bg-white px-4 text-[13px] font-semibold text-[#0F172A] hover:bg-slate-50 active:scale-[0.97] dark:border-slate-600 dark:bg-[#1B2C45] dark:text-white"
            >
              Batal
            </button>

            {step === 1 && (
              <button
                type="button"
                onClick={goToStep2}
                className="inline-flex min-h-[42px] items-center gap-1.5 rounded-xl border border-[#1D4ED8]/20 bg-[#2563EB] px-4 text-[13px] font-semibold text-white shadow-[0_2px_8px_rgba(37,99,235,0.16)] transition-all duration-200 ease-out hover:bg-[#1D4ED8] hover:shadow-[0_4px_12px_rgba(37,99,235,0.22)] active:scale-[0.97]"
              >
                <span>Lanjut: Pilih Produk</span>
                <ArrowRight size={15} aria-hidden="true" />
              </button>
            )}

            {step === 2 && (
              <button
                type="button"
                onClick={goToStep3}
                className="inline-flex min-h-[42px] items-center gap-1.5 rounded-xl border border-[#1D4ED8]/20 bg-[#2563EB] px-4 text-[13px] font-semibold text-white shadow-[0_2px_8px_rgba(37,99,235,0.16)] transition-all duration-200 ease-out hover:bg-[#1D4ED8] hover:shadow-[0_4px_12px_rgba(37,99,235,0.22)] active:scale-[0.97]"
              >
                <span>Lanjut: Pembayaran</span>
                <ArrowRight size={15} aria-hidden="true" />
              </button>
            )}

            {step === 3 && (
              <button
                type="button"
                onClick={handleSubmit}
                className="inline-flex min-h-[42px] items-center gap-1.5 rounded-xl border border-[#1D4ED8]/20 bg-[#2563EB] px-4 text-[13px] font-semibold text-white shadow-[0_2px_8px_rgba(37,99,235,0.16)] transition-all duration-200 ease-out hover:bg-[#1D4ED8] hover:shadow-[0_4px_12px_rgba(37,99,235,0.22)] active:scale-[0.97]"
              >
                <Check size={15} strokeWidth={2.5} aria-hidden="true" />
                <span>Buat Pesanan</span>
              </button>
            )}
          </div>
        </footer>
      </div>
    </div>,
    document.body,
  );
}
