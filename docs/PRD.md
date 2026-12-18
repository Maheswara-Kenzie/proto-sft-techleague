# PRD EXTENSION
# SCM — Business Intelligence & Decision Support

## 1. Product Direction

SCM merupakan AI-assisted Business Management and Decision Support System yang membantu pemilik toko mengelola operasional, memahami kondisi bisnis, menganalisis performa, serta mengevaluasi keputusan bisnis.

SCM tidak hanya berfungsi sebagai sistem pencatatan, tetapi juga menyediakan kemampuan analisis dan simulasi untuk membantu pemilik toko mengambil keputusan berdasarkan data.

AI assistant menjadi antarmuka interaksi pengguna terhadap kapabilitas sistem.

Perhitungan, validasi, business rules, dan pengendalian eksekusi tetap menjadi tanggung jawab backend.

## 2. Core Product Capabilities

SCM memiliki lima kapabilitas utama:

1. Financial Management.
2. Business Analytics.
3. Inventory Intelligence.
4. Decision Simulation.
5. AI Business Assistant.

SOP Management tetap menjadi bagian dari kemampuan manajemen operasional SCM.

## 3. Financial Management

Sistem harus menyediakan pencatatan dan pemantauan kondisi keuangan toko.

Informasi yang dikelola:

- Income.
- Fixed expenses.
- Variable expenses.
- Cost of Goods Sold.
- Gross profit.
- Net profit.
- Cash inflow.
- Cash outflow.
- Net cash flow.
- Cash balance.

Sistem harus membedakan pendapatan, laba, dan arus kas.

Dashboard harus memungkinkan pengguna melihat kondisi keuangan berdasarkan periode tertentu.

Detail formula akuntansi dan klasifikasi transaksi akan ditentukan dalam spesifikasi domain keuangan.

## 4. Business Analytics

Sistem harus mampu menganalisis performa bisnis berdasarkan data operasional.

Kemampuan analisis:

- Sales trend analysis.
- Product profitability analysis.
- Revenue growth analysis.
- Expense analysis.
- Business performance comparison.
- Product sales contribution.
- Demand trend analysis.

Analisis harus menjelaskan sumber data, periode pengamatan, dan keterbatasan informasi.

Tren internal berdasarkan riwayat toko harus dibedakan dari tren eksternal berdasarkan data pasar.

## 5. Inventory Intelligence

Sistem harus membantu pemilik toko memahami kondisi persediaan.

Kemampuan:

- Mengidentifikasi stok yang hampir habis.
- Mengidentifikasi stok berlebih.
- Mengidentifikasi produk dengan perputaran stok tinggi.
- Mengidentifikasi produk dengan perputaran stok rendah.
- Mengidentifikasi produk dengan peningkatan permintaan.
- Memberikan rekomendasi restock.
- Mengevaluasi potensi dead stock.

Rekomendasi harus mempertimbangkan data penjualan, stok tersedia, lead time pemasok, dan kebutuhan operasional.

## 6. Decision Simulation

Sistem harus menyediakan kemampuan simulasi keputusan bisnis berdasarkan data dan asumsi yang diberikan pengguna.

### 6.1 Product Profitability Simulation

Pengguna dapat mengevaluasi estimasi keuntungan produk berdasarkan:

- Harga jual.
- Harga pokok.
- Biaya variabel.
- Biaya transaksi.
- Biaya operasional yang relevan.
- Volume penjualan.

### 6.2 Inventory Decision Simulation

Pengguna dapat mengevaluasi keputusan:

- Menambah stok.
- Mengurangi pembelian.
- Menghentikan pembelian produk tertentu.
- Mengalokasikan modal ke produk lain.

Analisis menggunakan data permintaan, penjualan historis, persediaan, dan parameter pemasok jika tersedia.

### 6.3 Business Expansion Simulation

Pengguna dapat mengevaluasi rencana ekspansi berdasarkan:

- Modal awal.
- Biaya operasional tambahan.
- Estimasi pendapatan.
- Estimasi biaya.
- Proyeksi arus kas.
- Break-even point.
- Payback period.

### 6.4 Financing Simulation

Sistem harus memungkinkan pengguna mensimulasikan pengambilan pinjaman untuk pengembangan bisnis.

Input:

- Jumlah pinjaman.
- Suku bunga.
- Tenor.
- Biaya tambahan.
- Tujuan penggunaan pinjaman.
- Estimasi biaya ekspansi.

Backend mengevaluasi:

- Estimasi cicilan.
- Proyeksi arus kas.
- Kemampuan membayar kewajiban.
- Debt Service Coverage Ratio.
- Break-even point.
- Payback period.
- Risiko penurunan pendapatan.
- Sensitivitas terhadap perubahan biaya dan penjualan.

Hasil harus berupa simulasi dan penilaian risiko berdasarkan asumsi yang transparan.

Sistem tidak boleh menjamin bahwa pinjaman akan menghasilkan keuntungan atau bahwa bisnis pasti mampu membayar kewajiban.

## 7. AI Business Assistant

AI assistant menjadi antarmuka bahasa alami untuk mengakses kemampuan SCM.

Contoh permintaan:

- "Bagaimana kondisi keuangan tokoku bulan ini?"
- "Produk mana yang paling menguntungkan?"
- "Kenapa laba bulan ini menurun?"
- "Stok apa yang harus aku tambah?"
- "Produk mana yang berpotensi menjadi dead stock?"
- "Kalau aku menaikkan harga produk A, bagaimana dampaknya?"
- "Kalau aku menginvestasikan 30 juta, kapan modalnya kembali?"
- "Apakah cash flow tokoku cukup untuk mengambil pinjaman?"

AI harus mampu:

1. Memahami intent pengguna.
2. Mengidentifikasi parameter yang dibutuhkan.
3. Meminta klarifikasi jika informasi tidak lengkap.
4. Memilih tools yang relevan.
5. Mengirim structured tool request.
6. Menjelaskan hasil backend kepada pengguna.

AI tidak boleh menghitung atau menentukan hasil simulasi secara bebas apabila backend menyediakan perhitungan deterministik.

## 8. Backend Decision Engine

Decision Engine merupakan komponen backend yang bertanggung jawab menjalankan simulasi dan evaluasi keputusan.

Tanggung jawab:

- Mengelola parameter simulasi.
- Mengambil data historis yang relevan.
- Menjalankan formula dan business rules.
- Menjalankan skenario.
- Menghitung indikator hasil.
- Menghasilkan structured result.
- Mencatat parameter dan asumsi simulasi.

Setiap hasil simulasi harus dapat ditelusuri ke data dan asumsi yang digunakan.

## 9. Architectural Boundaries

Pembagian tanggung jawab:

| Component | Responsibility |
|---|---|
| LLM | Intent understanding, reasoning, tool selection |
| Orchestrator | Workflow state, routing, clarification, approval |
| Tool Registry | Tool definition and schema |
| Tool Executor | Controlled tool execution |
| Domain Services | Business logic |
| Analytics Engine | Business metrics and analysis |
| Decision Engine | Simulation and decision evaluation |
| PostgreSQL | Persistent source of truth |

LLM tidak boleh:

- Mengakses database secara langsung.
- Menjalankan SQL secara bebas.
- Menentukan kelayakan pinjaman secara mandiri.
- Mengubah data operasional tanpa backend validation.
- Menghasilkan klaim pasar tanpa sumber data.

## 10. Data and Evidence Requirements

Setiap analisis dan simulasi harus memiliki:

- Data source.
- Observation period.
- Calculation method.
- Assumptions.
- Result.
- Limitations.

Jika data tidak cukup, sistem harus menyatakan keterbatasannya.

Data historis toko tidak boleh diperlakukan sebagai representasi keseluruhan pasar.

## 11. Implementation Priority

Urutan prioritas pengembangan:

1. Backend foundation.
2. Authentication.
3. Financial transaction and revenue recording.
4. Financial dashboard.
5. Sales and product analytics.
6. Inventory intelligence.
7. Product profitability simulator.
8. Business expansion simulator.
9. Financing simulator.
10. AI orchestration and tool execution integration.

Urutan ini merupakan usulan prioritas dan harus diselaraskan dengan PRD utama serta kesiapan data.

## 12. Open Questions

- Bagaimana definisi income dan revenue yang digunakan?
- Bagaimana klasifikasi fixed dan variable expenses?
- Apakah sistem mengelola transaksi kas dan nonkas?
- Apakah data penjualan dimasukkan manual atau diimpor?
- Bagaimana perhitungan HPP dilakukan?
- Bagaimana data pasar eksternal diperoleh?
- Bagaimana demand forecasting dilakukan?
- Apakah sistem mendukung lebih dari satu toko per pengguna?
- Bagaimana metode perhitungan bunga pinjaman?
- Apakah financing assessment hanya simulasi internal atau kelak terhubung dengan lembaga pembiayaan?
- Bagaimana threshold risiko ditentukan dan dikalibrasi?
- Apakah keputusan ekspansi membutuhkan persetujuan pengguna sebelum dicatat sebagai rencana operasional?

Semua pertanyaan tersebut harus diselesaikan sebelum implementasi fitur terkait.