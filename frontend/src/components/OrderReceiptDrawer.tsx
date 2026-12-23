import { useEffect, useLayoutEffect, useMemo, useState } from "react";
import { createPortal } from "react-dom";
import {
  Box,
  Check,
  Copy,
  History,
  PauseCircle,
  Printer,
  RefreshCw,
  X,
} from "lucide-react";

export type OrderStatus =
  | "belum_bayar"
  | "perlu_dikemas"
  | "dikirim"
  | "selesai"
  | "dibatalkan";

export type QcStatus = "Pass" | "Recheck" | "Fail";
export type PaymentMethod = "QRIS" | "Transfer Bank" | "COD";
export type AiFlag = "Stuck >24h" | "QC Fail Hold" | "Hold Manual" | null;

export interface QcHistoryEntry {
  time: string;
  actor: string;
  status: QcStatus;
  note: string;
}

export interface OrderItem {
  id: string;
  sku: string;
  name: string;
  price: number;
  discount: number;
  qty: number;
  qcStatus: QcStatus;
}

export interface OrderRecord {
  id: string;
  orderNumber: string;
  isStuck: boolean;
  customerName: string;
  isRepeatCustomer: boolean;
  phone: string;
  city: string;
  address: string;
  dateLabel: string;
  receiptDateLabel: string;
  isoDate: string;
  status: OrderStatus;
  paymentMethod: PaymentMethod;
  qcStatus: QcStatus;
  qcVerifier: string;
  qcNote: string;
  qcHistory: QcHistoryEntry[];
  aiFlag: AiFlag;
  note: string;
  shippingFee: number;
  courierLabel: string;
  items: OrderItem[];
  overrideItemTotal?: number;
  overrideGrandTotal?: number;
}

export const ORDER_STATUS_META: Record<
  OrderStatus,
  { label: string; badgeClass: string; receiptPillClass: string }
> = {
  belum_bayar: {
    label: "Belum Bayar",
    badgeClass: "bg-[#F1F5F9] text-[#475569] dark:bg-slate-800 dark:text-slate-300",
    receiptPillClass: "bg-[#F1F5F9] text-[#475569]",
  },
  perlu_dikemas: {
    label: "Perlu Dikemas",
    badgeClass: "bg-[#EFF6FF] text-[#1D4ED8] dark:bg-blue-950/60 dark:text-blue-300",
    receiptPillClass: "bg-[#FEF3C7] text-[#92400E]",
  },
  dikirim: {
    label: "Dikirim",
    badgeClass: "bg-[#E0F2FE] text-[#0369A1] dark:bg-sky-950/60 dark:text-sky-300",
    receiptPillClass: "bg-[#E0F2FE] text-[#0369A1]",
  },
  selesai: {
    label: "Selesai",
    badgeClass: "bg-[#DCFCE7] text-[#15803D] dark:bg-emerald-950/60 dark:text-emerald-300",
    receiptPillClass: "bg-[#DCFCE7] text-[#15803D]",
  },
  dibatalkan: {
    label: "Dibatalkan",
    badgeClass: "bg-[#FFF1F2] text-[#BE123C] dark:bg-rose-950/60 dark:text-rose-300",
    receiptPillClass: "bg-[#FFF1F2] text-[#BE123C]",
  },
};

export const QC_BADGE_META: Record<
  QcStatus,
  { label: string; className: string; receiptLabel: string; receiptPill: string }
> = {
  Pass: {
    label: "Pass",
    className: "bg-[#DCFCE7] text-[#15803D] dark:bg-emerald-950/60 dark:text-emerald-300",
    receiptLabel: "QC PASSED",
    receiptPill: "bg-[#DCFCE7] text-[#15803D]",
  },
  Recheck: {
    label: "Recheck",
    className: "bg-[#FEF3C7] text-[#92400E] dark:bg-amber-950/60 dark:text-amber-300",
    receiptLabel: "QC RECHECK",
    receiptPill: "bg-[#FEF3C7] text-[#92400E]",
  },
  Fail: {
    label: "Fail",
    className: "bg-[#FFF1F2] text-[#BE123C] dark:bg-rose-950/60 dark:text-rose-300",
    receiptLabel: "QC FAILED",
    receiptPill: "bg-[#FFF1F2] text-[#BE123C]",
  },
};

export function formatRupiah(value: number): string {
  return `Rp ${new Intl.NumberFormat("id-ID", { maximumFractionDigits: 0 }).format(
    Math.max(0, Math.round(value)),
  )}`;
}

export function getOrderTotals(order: OrderRecord) {
  const totalQty = order.items.reduce((sum, item) => sum + item.qty, 0);
  const grossSubtotal = order.items.reduce((sum, item) => sum + item.price * item.qty, 0);
  const totalDiscount = order.items.reduce((sum, item) => sum + item.discount * item.qty, 0);
  const itemNetTotal = order.overrideItemTotal ?? grossSubtotal - totalDiscount;
  const grandTotal =
    order.overrideGrandTotal ?? Math.max(0, itemNetTotal + order.shippingFee);
  return { totalQty, grossSubtotal, totalDiscount, itemNetTotal, grandTotal };
}

function generateBarcodePattern(seedText: string): Array<{ x: number; width: number }> {
  let hash = 2166136261;
  for (let i = 0; i < seedText.length; i += 1) {
    hash ^= seedText.charCodeAt(i);
    hash = Math.imul(hash, 16777619);
  }
  const bars: Array<{ x: number; width: number }> = [];
  let cursor = 0;
  for (let i = 0; i < 62; i += 1) {
    hash ^= i * 2654435761;
    hash = Math.imul(hash, 16777619);
    const barWidth = (Math.abs(hash) % 3) + 1;
    const gapWidth = (Math.abs(hash >> 3) % 2) + 1.5;
    bars.push({ x: cursor, width: barWidth });
    cursor += barWidth + gapWidth;
  }
  return bars;
}

function JaggedEdge({ flip = false }: { flip?: boolean }) {
  const width = 420;
  const tooth = 14;
  const height = 11;
  const count = Math.ceil(width / tooth);
  const points: string[] = [];

  if (!flip) {
    points.push(`0,${height}`);
    for (let i = 0; i < count; i += 1) {
      const startX = i * tooth;
      const tipY = i % 3 === 0 ? 1 : i % 2 === 0 ? 3 : 2;
      points.push(`${startX + tooth * 0.5},${tipY}`);
      points.push(`${startX + tooth},${height - (i % 2 === 0 ? 0.5 : 2)}`);
    }
    points.push(`${width},${height}`);
  } else {
    points.push(`0,0`);
    for (let i = 0; i < count; i += 1) {
      const startX = i * tooth;
      const tipY = i % 3 === 0 ? height - 1 : i % 2 === 0 ? height - 3 : height - 2;
      points.push(`${startX + tooth * 0.5},${tipY}`);
      points.push(`${startX + tooth},${i % 2 === 0 ? 0.5 : 2}`);
    }
    points.push(`${width},0`);
  }

  return (
    <svg
      className="block h-[11px] w-full select-none"
      viewBox={`0 0 ${width} ${height}`}
      preserveAspectRatio="none"
      aria-hidden="true"
    >
      <polygon points={points.join(" ")} fill="#FBFBF9" />
    </svg>
  );
}

interface SpotlightRect {
  top: number;
  left: number;
  width: number;
  height: number;
}

interface OrderReceiptDrawerProps {
  order: OrderRecord | null;
  anchorRowEl: HTMLTableRowElement | null;
  onClose: () => void;
  onPackOrder: (orderId: string) => void;
  onPrintLabel: (order: OrderRecord) => void;
  onHoldOrder: (orderId: string) => void;
  onRequestRecheck: (orderId: string) => void;
}

export default function OrderReceiptDrawer({
  order,
  anchorRowEl,
  onClose,
  onPackOrder,
  onPrintLabel,
  onHoldOrder,
  onRequestRecheck,
}: OrderReceiptDrawerProps) {
  const [copied, setCopied] = useState(false);
  const [showQcHistory, setShowQcHistory] = useState(false);
  const [spotRect, setSpotRect] = useState<SpotlightRect | null>(null);

  useEffect(() => {
    setCopied(false);
    setShowQcHistory(false);
  }, [order?.id]);

  useEffect(() => {
    if (!order) return;
    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") onClose();
    }
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [order, onClose]);

  useLayoutEffect(() => {
    if (!order || !anchorRowEl) {
      setSpotRect(null);
      return;
    }

    function measure() {
      if (!anchorRowEl) return;
      const rect = anchorRowEl.getBoundingClientRect();
      if (rect.width === 0 || rect.height === 0) {
        setSpotRect(null);
        return;
      }
      setSpotRect({
        top: rect.top,
        left: rect.left,
        width: rect.width,
        height: rect.height,
      });
    }

    measure();
    const timer = window.setTimeout(measure, 320);
    window.addEventListener("resize", measure);
    window.addEventListener("scroll", measure, true);
    return () => {
      window.clearTimeout(timer);
      window.removeEventListener("resize", measure);
      window.removeEventListener("scroll", measure, true);
    };
  }, [order, anchorRowEl]);

  const barcodeBars = useMemo(
    () => (order ? generateBarcodePattern(order.orderNumber) : []),
    [order],
  );

  const barcodeWidth = useMemo(() => {
    if (barcodeBars.length === 0) return 260;
    const last = barcodeBars[barcodeBars.length - 1];
    return Math.ceil(last.x + last.width);
  }, [barcodeBars]);

  if (!order) return null;

  const totals = getOrderTotals(order);
  const statusMeta = ORDER_STATUS_META[order.status];
  const qcMeta = QC_BADGE_META[order.qcStatus];

  async function handleCopyOrderNumber() {
    if (!order) return;
    try {
      await navigator.clipboard.writeText(`#${order.orderNumber}`);
    } catch {
      // Clipboard API may be unavailable in restricted contexts.
    }
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1800);
  }

  const maxSpotWidth =
    typeof window !== "undefined" ? Math.max(280, window.innerWidth - 456) : 760;

  return createPortal(
    <div
      data-tw-reset
      className="fixed inset-0 z-50 font-ui"
      role="dialog"
      aria-modal="true"
      aria-labelledby="order-receipt-title"
    >
      <div
        className="fixed inset-0 z-40 bg-slate-900/40 backdrop-blur-[1.5px] animate-overlay-fade-in"
        onClick={onClose}
        aria-hidden="true"
      />

      {/* Portal row clone keeps the active order bright above the dimmed overlay */}
      {spotRect && (
        <div
          className="fixed z-50 hidden lg:flex items-center justify-between gap-3 rounded-xl border border-slate-200 border-l-4 border-l-[#2563EB] bg-white px-4 py-2.5 text-[#0F172A] shadow-[0_14px_38px_rgba(15,23,42,0.32)] transition-[top,left,width] duration-200"
          style={{
            top: `${Math.max(12, Math.min(spotRect.top, window.innerHeight - spotRect.height - 12))}px`,
            left: `${Math.max(12, spotRect.left)}px`,
            width: `${Math.min(spotRect.width, maxSpotWidth)}px`,
            minHeight: `${Math.max(58, spotRect.height)}px`,
          }}
        >
          <div className="flex items-center gap-3 min-w-0">
            <span
              className="grid h-[18px] w-[18px] shrink-0 place-items-center rounded-[5px] bg-[#2563EB] text-white"
              aria-hidden="true"
            >
              <Check size={12} strokeWidth={3} />
            </span>
            <div className="min-w-0">
              <div className="text-[13px] font-bold text-[#0F172A] whitespace-nowrap">
                #{order.orderNumber}
              </div>
              {order.isStuck && (
                <div className="text-[11px] font-semibold text-[#C2410C]">Stuck</div>
              )}
            </div>
          </div>

          <div className="min-w-0 hidden xl:block">
            <div className="truncate text-[13px] font-semibold text-[#0F172A]">
              {order.customerName}
            </div>
            {order.isRepeatCustomer && (
              <div className="text-[11px] text-[#64748B]">Repeat Customer</div>
            )}
          </div>

          <div className="hidden xl:block text-[12px] text-[#475569] whitespace-nowrap">
            {order.dateLabel}
          </div>

          <div className="text-[12.5px] font-semibold text-[#0F172A] whitespace-nowrap">
            {totals.totalQty} Item · {formatRupiah(totals.itemNetTotal)}
          </div>

          <div className="flex flex-col items-start gap-0.5 shrink-0">
            <span
              className={`rounded-full px-2.5 py-0.5 text-[11px] font-semibold whitespace-nowrap ${statusMeta.badgeClass}`}
            >
              {statusMeta.label}
            </span>
            <span className="text-[11px] text-[#64748B] pl-1">{order.paymentMethod}</span>
          </div>

          <span
            className={`hidden sm:inline-flex shrink-0 rounded-full px-2.5 py-0.5 text-[11px] font-semibold ${qcMeta.className}`}
          >
            {qcMeta.label}
          </span>

          <button
            type="button"
            onClick={onClose}
            className="shrink-0 rounded-lg border-0 bg-[#2563EB] px-3.5 py-1.5 text-[12px] font-semibold text-white hover:bg-[#1D4ED8] active:scale-[0.97]"
          >
            Detail
          </button>
        </div>
      )}

      <aside
        className="fixed inset-y-0 right-0 z-50 flex w-full max-w-[428px] flex-col overflow-y-auto px-3.5 py-4 sm:px-5 sm:py-5 animate-drawer-slide-in"
        style={{ backgroundColor: "transparent" }}
      >
        <div className="relative ml-auto flex w-full max-w-[388px] flex-col gap-[14px]">
          <button
            type="button"
            onClick={onClose}
            aria-label="Tutup detail pesanan"
            className="absolute -right-1 -top-2 z-20 grid h-11 w-11 place-items-center rounded-full border border-[#E2E8F0] bg-white text-[#475569] shadow-md hover:bg-slate-50 hover:text-[#0F172A] active:scale-[0.95] sm:-right-2 sm:h-9 sm:w-9"
          >
            <X size={16} aria-hidden="true" />
          </button>

          <article className="relative flex flex-col drop-shadow-[0_18px_36px_rgba(15,23,42,0.28)]">
            <JaggedEdge />
            <div
              className="px-5 py-4 text-[#0F172A]"
              style={{
                background:
                  "linear-gradient(158deg, #FFFFFF 0%, #F7F7F4 26%, #FFFFFF 48%, #F3F3EF 72%, #FCFCFA 100%)",
              }}
            >
              <div className="flex items-start justify-between gap-2 pr-8 sm:pr-4">
                <h2
                  id="order-receipt-title"
                  className="m-0 font-display text-[17px] font-bold leading-snug tracking-tight text-[#0F172A]"
                >
                  Detail Pesanan #{order.orderNumber}
                </h2>
                <button
                  type="button"
                  onClick={handleCopyOrderNumber}
                  aria-label="Salin nomor pesanan"
                  title="Salin nomor pesanan"
                  className="grid h-9 w-9 shrink-0 place-items-center rounded-md border-0 bg-transparent text-[#475569] hover:bg-slate-200/70 hover:text-[#0F172A]"
                >
                  {copied ? (
                    <Check size={14} className="text-[#15803D]" aria-hidden="true" />
                  ) : (
                    <Copy size={14} aria-hidden="true" />
                  )}
                </button>
              </div>

              <div className="mt-2 flex flex-wrap items-center gap-2">
                <span
                  className={`inline-flex items-center rounded-md px-2 py-0.5 text-[11px] font-semibold ${statusMeta.receiptPillClass}`}
                >
                  {statusMeta.label} · Bayar {order.paymentMethod}
                </span>
                {copied && (
                  <span className="text-[11px] font-medium text-[#15803D]">
                    Nomor tersalin
                  </span>
                )}
              </div>

              <hr className="my-3.5 border-0 border-t border-slate-200/90" />

              <div>
                <p className="m-0 text-[13.5px] font-bold text-[#0F172A]">
                  {order.customerName}
                </p>
                <p className="m-0 mt-0.5 text-[12px] text-[#475569]">
                  ({order.phone}) - {order.city}
                </p>
              </div>

              <hr className="my-3 border-0 border-t border-slate-200/90" />

              <div>
                <p className="m-0 text-[11.5px] font-medium text-[#64748B]">Catatan:</p>
                <p className="m-0 mt-0.5 text-[12.5px] leading-relaxed text-[#334155]">
                  {order.note || "Tidak ada catatan khusus dari pelanggan."}
                </p>
              </div>

              <hr className="my-3 border-0 border-t border-slate-200/90" />

              <div>
                <p className="m-0 mb-2 text-[12px] font-bold text-[#0F172A]">
                  Daftar Produk
                </p>
                <ul className="m-0 flex list-none flex-col gap-2.5 p-0">
                  {order.items.map((item) => {
                    const itemMeta = QC_BADGE_META[item.qcStatus];
                    const itemSubtotal = (item.price - item.discount) * item.qty;
                    return (
                      <li key={item.id} className="flex flex-col gap-0.5">
                        <div className="flex items-start justify-between gap-2">
                          <span className="text-[12.5px] font-bold text-[#0F172A]">
                            {item.qty}x {item.name}
                          </span>
                          <span
                            className={`shrink-0 rounded-md px-2 py-0.5 text-[10.5px] font-semibold ${itemMeta.receiptPill}`}
                          >
                            {itemMeta.label}
                          </span>
                        </div>
                        <p className="m-0 text-[11.5px] text-[#475569]">
                          {formatRupiah(item.price)}
                          {item.discount > 0 && (
                            <span className="ml-1 font-medium text-[#BE123C]">
                              (Diskon: {formatRupiah(item.discount * item.qty)})
                            </span>
                          )}
                        </p>
                        <p className="m-0 text-[12px] font-semibold text-[#0F172A]">
                          Subtotal: {formatRupiah(itemSubtotal)}
                        </p>
                      </li>
                    );
                  })}
                </ul>

                <button
                  type="button"
                  onClick={() => setShowQcHistory((prev) => !prev)}
                  className="mt-2.5 inline-flex items-center gap-1.5 rounded-md border-0 bg-transparent px-0 py-1 text-[11.5px] font-semibold text-[#1D4ED8] hover:text-[#1E40AF]"
                >
                  <History size={13} aria-hidden="true" />
                  <span>
                    {showQcHistory ? "Sembunyikan Riwayat QC" : "Lihat Riwayat QC"}
                  </span>
                </button>

                {showQcHistory && (
                  <div className="mt-2 rounded-lg border border-slate-200 bg-slate-50/90 p-2.5">
                    <ul className="m-0 flex list-none flex-col gap-2 p-0">
                      {order.qcHistory.map((entry, idx) => (
                        <li
                          key={`${entry.time}-${idx}`}
                          className="text-[11px] leading-snug text-[#334155]"
                        >
                          <div className="flex items-center justify-between gap-2">
                            <span className="font-semibold text-[#0F172A]">
                              {entry.actor} · {entry.status}
                            </span>
                            <span className="text-[#64748B]">{entry.time}</span>
                          </div>
                          <p className="m-0 mt-0.5 text-[#475569]">{entry.note}</p>
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
              </div>

              <hr className="my-3 border-0 border-t border-slate-200/90" />

              <div className="flex flex-col gap-1.5">
                <p className="m-0 mb-0.5 text-[12px] font-semibold text-[#334155]">
                  Ringkasan
                </p>
                <div className="flex items-center justify-between text-[12px] text-[#475569]">
                  <span>Total Barang</span>
                  <span className="font-semibold text-[#0F172A]">{totals.totalQty}</span>
                </div>
                <div className="flex items-center justify-between text-[12px] text-[#475569]">
                  <span>Diskon</span>
                  <span className="font-semibold text-[#0F172A]">
                    {formatRupiah(totals.totalDiscount)}
                  </span>
                </div>
                <div className="flex items-center justify-between text-[12px] text-[#475569]">
                  <span>Ongkir</span>
                  <span className="font-semibold text-[#0F172A]">
                    {formatRupiah(order.shippingFee)}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between border-t border-dashed border-slate-300 pt-2">
                  <span className="font-display text-[13.5px] font-bold text-[#0F172A]">
                    Total Akhir
                  </span>
                  <span className="font-display text-[15px] font-extrabold text-[#0F172A]">
                    {formatRupiah(totals.grandTotal)}
                  </span>
                </div>
              </div>

              <div
                className="my-4 h-px w-full"
                style={{
                  background:
                    "linear-gradient(90deg, transparent, rgba(15,23,42,0.12) 20%, rgba(15,23,42,0.18) 50%, rgba(15,23,42,0.1) 80%, transparent)",
                }}
                aria-hidden="true"
              />

              <div>
                <p className="m-0 text-[11.5px] font-medium text-[#64748B]">Label QC</p>
                <div className="mt-1.5 flex flex-wrap items-center gap-2">
                  <span
                    className={`rounded-md px-2 py-0.5 text-[10.5px] font-extrabold tracking-wide ${qcMeta.receiptPill}`}
                  >
                    {qcMeta.receiptLabel}
                  </span>
                  <span className="text-[11.5px] font-semibold text-[#334155]">
                    {order.qcVerifier}
                  </span>
                </div>
                <p className="m-0 mt-1 text-[11.5px] text-[#475569]">
                  Catatan: {order.qcNote}
                </p>
              </div>

              <div className="mt-4 flex flex-col items-center">
                <svg
                  className="h-9 w-full max-w-[290px]"
                  viewBox={`0 0 ${barcodeWidth} 36`}
                  preserveAspectRatio="none"
                  role="img"
                  aria-label={`Barcode pesanan ${order.orderNumber}`}
                >
                  {barcodeBars.map((bar, index) => (
                    <rect
                      key={index}
                      x={bar.x}
                      y={0}
                      width={bar.width}
                      height={36}
                      fill={index % 7 === 0 ? "#475569" : "#1E293B"}
                      opacity={0.78}
                    />
                  ))}
                </svg>
                <p className="m-0 mt-1.5 text-[10.5px] font-medium tracking-wider text-[#64748B]">
                  {order.orderNumber} · {order.receiptDateLabel}
                </p>
              </div>
            </div>
            <JaggedEdge flip />
          </article>

          <section
            className="rounded-2xl border border-[#E2E8F0] bg-white p-3.5 shadow-[0_14px_32px_rgba(15,23,42,0.22)] dark:border-slate-700 dark:bg-[#15243A]"
            aria-label="Aksi pesanan"
          >
            <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
              <button
                type="button"
                onClick={() => onPackOrder(order.id)}
                className="flex min-h-[44px] items-center justify-center gap-2 rounded-xl border border-[#1D4ED8]/20 bg-[#2563EB] px-3 py-2.5 text-[12.5px] font-semibold text-white shadow-[0_2px_8px_rgba(37,99,235,0.16)] transition-all duration-200 ease-out hover:bg-[#1D4ED8] hover:shadow-[0_4px_12px_rgba(37,99,235,0.22)] active:scale-[0.97]"
              >
                <Box size={15} aria-hidden="true" />
                <span>Kemas Pesanan</span>
              </button>

              <button
                type="button"
                onClick={() => onPrintLabel(order)}
                className="flex min-h-[44px] items-center justify-center gap-2 rounded-xl border border-[#CBD5E1] bg-white px-3 py-2.5 text-[12.5px] font-semibold text-[#0F172A] hover:bg-slate-50 active:scale-[0.97] dark:border-slate-600 dark:bg-[#1B2C45] dark:text-slate-100"
              >
                <Printer size={15} aria-hidden="true" />
                <span>Cetak Label</span>
              </button>

              <button
                type="button"
                onClick={() => onHoldOrder(order.id)}
                className="flex min-h-[44px] items-center justify-center gap-1.5 rounded-xl border border-[#CBD5E1] bg-white px-2.5 py-2.5 text-[12px] font-semibold text-[#0F172A] hover:bg-amber-50 hover:border-amber-300 hover:text-[#92400E] active:scale-[0.97] dark:border-slate-600 dark:bg-[#1B2C45] dark:text-slate-100"
              >
                <PauseCircle size={15} className="shrink-0" aria-hidden="true" />
                <span className="truncate">Tahan Pesanan (Hold)</span>
              </button>

              <button
                type="button"
                onClick={() => onRequestRecheck(order.id)}
                className="flex min-h-[44px] items-center justify-center gap-1.5 rounded-xl border border-[#CBD5E1] bg-white px-2.5 py-2.5 text-[12px] font-semibold text-[#0F172A] hover:bg-blue-50 hover:border-blue-300 hover:text-[#1D4ED8] active:scale-[0.97] dark:border-slate-600 dark:bg-[#1B2C45] dark:text-slate-100"
              >
                <RefreshCw size={15} className="shrink-0" aria-hidden="true" />
                <span className="truncate">Minta Recheck QC</span>
              </button>
            </div>
          </section>
        </div>
      </aside>
    </div>,
    document.body,
  );
}
