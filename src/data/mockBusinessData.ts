export type Period = "harian" | "mingguan" | "bulanan";
export type MarketTrend = "naik" | "stabil" | "menurun";
export type InventoryGroup = "menipis" | "lambat" | "tinggi";

export interface BusinessProduct {
  id: string;
  name: string;
  unitsSold: number;
  sellingPrice: number;
  cost: number;
  trend: MarketTrend;
  insight: string;
}

export interface InventoryItem {
  id: string;
  name: string;
  stock: number;
  averageSold: number;
  group: InventoryGroup;
  recommendation: string;
}

export const dashboardTotals = {
  income: 12_450_000,
  fixedExpense: 3_200_000,
  variableExpense: 4_620_000,
  netProfit: 4_630_000,
  cashFlow: 4_630_000,
  profitMargin: 37.2,
};

export const comparisonData: Record<Period, Array<{ label: string; income: number; outcome: number }>> = {
  harian: [
    { label: "08.00", income: 480_000, outcome: 280_000 },
    { label: "10.00", income: 720_000, outcome: 390_000 },
    { label: "12.00", income: 560_000, outcome: 420_000 },
    { label: "14.00", income: 930_000, outcome: 510_000 },
    { label: "16.00", income: 810_000, outcome: 620_000 },
    { label: "18.00", income: 1_140_000, outcome: 740_000 },
  ],
  mingguan: [
    { label: "Sen", income: 1_650_000, outcome: 1_120_000 },
    { label: "Sel", income: 1_820_000, outcome: 1_240_000 },
    { label: "Rab", income: 1_540_000, outcome: 1_080_000 },
    { label: "Kam", income: 2_140_000, outcome: 1_360_000 },
    { label: "Jum", income: 2_320_000, outcome: 1_490_000 },
    { label: "Sab", income: 2_980_000, outcome: 1_820_000 },
    { label: "Min", income: 2_000_000, outcome: 1_710_000 },
  ],
  bulanan: [
    { label: "Jan", income: 9_800_000, outcome: 6_900_000 },
    { label: "Feb", income: 10_400_000, outcome: 7_200_000 },
    { label: "Mar", income: 11_150_000, outcome: 7_480_000 },
    { label: "Apr", income: 10_900_000, outcome: 7_050_000 },
    { label: "Mei", income: 11_800_000, outcome: 7_630_000 },
    { label: "Jun", income: 12_450_000, outcome: 7_820_000 },
  ],
};

export const latestTransactions = [
  { id: "TRX-2406", description: "Penjualan Tas Kanvas", date: "18 Jun 2026", amount: 425_000, type: "masuk" as const },
  { id: "TRX-2405", description: "Pembelian bahan kain", date: "18 Jun 2026", amount: 280_000, type: "keluar" as const },
  { id: "TRX-2404", description: "Penjualan Botol Minum", date: "17 Jun 2026", amount: 360_000, type: "masuk" as const },
  { id: "TRX-2403", description: "Tagihan listrik toko", date: "17 Jun 2026", amount: 195_000, type: "keluar" as const },
];

export const products: BusinessProduct[] = [
  { id: "TSK-014", name: "Tas Selempang Kanvas", unitsSold: 86, sellingPrice: 185_000, cost: 112_000, trend: "naik", insight: "Minat meningkat. Pertahankan stok warna terlaris dan pantau biaya bahan." },
  { id: "BMS-067", name: "Botol Minum Stainless", unitsSold: 74, sellingPrice: 145_000, cost: 88_000, trend: "naik", insight: "Permintaan tumbuh. Jadwalkan pemesanan ulang sebelum stok menipis." },
  { id: "KPO-203", name: "Kaos Polos Oversize", unitsSold: 58, sellingPrice: 120_000, cost: 79_000, trend: "stabil", insight: "Penjualan konsisten. Jaga variasi ukuran tanpa menambah stok berlebih." },
  { id: "DOM-011", name: "Dompet Kulit Sintetis", unitsSold: 29, sellingPrice: 98_000, cost: 72_000, trend: "menurun", insight: "Perputaran melambat. Uji bundel atau hentikan pembelian ulang sementara." },
];

export const inventoryItems: InventoryItem[] = [
  { id: "KBL-028", name: "Kabel Pengisi Daya", stock: 0, averageSold: 18, group: "menipis", recommendation: "Stok habis. Periksa pemasok sebelum menerima pesanan baru." },
  { id: "TSK-014", name: "Tas Selempang Kanvas", stock: 8, averageSold: 24, group: "menipis", recommendation: "Tambah 20 unit untuk menjaga persediaan." },
  { id: "BMS-067", name: "Botol Minum Stainless", stock: 12, averageSold: 21, group: "menipis", recommendation: "Pesan ulang 15 unit setelah cek pemasok." },
  { id: "DOM-011", name: "Dompet Kulit Sintetis", stock: 96, averageSold: 8, group: "lambat", recommendation: "Tunda pembelian dan tawarkan sebagai produk bundel." },
  { id: "LMP-008", name: "Lampu Meja Lipat", stock: 72, averageSold: 9, group: "lambat", recommendation: "Kurangi stok berikutnya, uji promo untuk sisa barang." },
  { id: "KPO-203", name: "Kaos Polos Oversize", stock: 34, averageSold: 32, group: "tinggi", recommendation: "Pantau ukuran populer dan siapkan stok tambahan." },
  { id: "TMB-032", name: "Tempat Makan Susun", stock: 27, averageSold: 29, group: "tinggi", recommendation: "Tambah 18 unit untuk memenuhi permintaan." },
];

export const profitMix = [
  { name: "Laba bersih", value: dashboardTotals.netProfit, color: "var(--chart-income)" },
  { name: "Pengeluaran tetap", value: dashboardTotals.fixedExpense, color: "var(--chart-fixed)" },
  { name: "Pengeluaran tidak tetap", value: dashboardTotals.variableExpense, color: "var(--chart-variable)" },
];

export const sampleDataNotice = "Data contoh untuk simulasi. Ganti dengan data toko sebelum mengambil keputusan.";
