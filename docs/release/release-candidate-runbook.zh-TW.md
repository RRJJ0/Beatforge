# Windows 候選版驗收手冊

[English](release-candidate-runbook.md) · [開發者文件](../development/README.zh-TW.md)

公開前可完成的必要檢查須通過並記錄，且由版本負責人批准後，才能標記或發布正式版本。
本機 unsigned／dirty smoke artifact 永遠不能當公開候選版。程式設定的
`/releases/latest/` 正式端點必須有公開、非 prerelease 的 Release 才能驗收 0.3.0；
這項屬於發布後檢查，若失敗應撤下 `latest.json`。

## 建置與來源紀錄

1. 審閱 release notes、已知問題、第三方聲明、FFmpeg 授權，以及固定模型的
   重新散布權與訓練來源說明。
2. 提交所有預定內容，從精確 revision 的乾淨 checkout 建置。
3. 明確設定與程式內公鑰相符、可長期保管的 updater 私鑰；勿存入 repository 或
   artifact。若採 Windows 已簽章模式，另需可信任的 Code Signing certificate
   與 timestamp URL；明確揭露的 unsigned-public 模式不需要這兩項。
4. 免費的 unsigned-public 模式執行
   `./scripts/Build-ReleaseCandidate.ps1 -AllowUnsignedPublicRelease`；
   具 CA 憑證的 signed 模式省略此參數。`-AllowUnsignedLocalSmoke` 不可發布。
   保留測試輸出、Git commit 與完整 artifact。核對 updater 密碼學簽章、
   `SHA256SUMS.txt`、`build-provenance.json` 及 `releaseMode`；signed 模式
   還要核對兩個 Authenticode 簽章、Publisher 與 timestamp。產生 checksum
   後不得修改任何檔案。
5. unsigned-public Release 必須顯著說明沒有 Windows Authenticode 簽章，
   Windows 可能顯示安全警告；不得宣稱已驗證 Publisher，也不要叫使用者關閉
   防護。先把 installer 與 `.sig` 上傳到 `latest.json` 指定位置，確認可以
   存取及驗證後才發布 `latest.json`。目前程式的 `/releases/latest/` 端點
   需要已公開、非 prerelease 的 GitHub Release；draft 或 prerelease 不會成為 latest。

## Windows 環境驗收紀錄

記錄 Windows build、帳號／VM、GPU／驅動、Git commit、artifact checksum、
日期、測試者、實際結果與證據位置。生命週期腳本只能在一次性帳號／VM 執行，
不可用有真實 Beatforge 資料的帳號。

使用者於 2026-10-17 回報以下本機驗收項目均通過。這是使用者回報，並非獨立蒐集
的證據；Windows build、測試帳號細節、這些檢查所用的精確 artifact／checksum，
以及畫面或日誌尚未提供。正式 GitHub 更新端點須待發布後才能標記為已測。

| 檢查 | 結果／證據 |
| --- | --- |
| 安裝；記錄 signed／unsigned 模式下的 Publisher／SmartScreen 實際顯示 | 使用者於 2026-10-17 回報通過；實際提示與證據未附。 |
| 首次啟動與 runtime／模型設定 | 使用者於 2026-10-17 回報通過；證據未附。 |
| 生成至少一筆測試譜面 | 使用者於 2026-10-17 回報通過；證據未附。 |
| Validation 結果與警告可理解 | 使用者於 2026-10-17 回報通過；證據未附。 |
| 預覽並匯入 osu!；檢查 editor 的音訊與 timing | 使用者於 2026-10-17 回報通過；證據未附。 |
| 匯出診斷並檢查沒有歌曲／私密資料 | 使用者於 2026-10-17 回報通過；證據未附。 |
| 重新安裝後設定、模型、任務與輸出保留 | 使用者於 2026-10-17 回報通過；證據未附。 |
| 解除安裝後使用者資料保留、程式移除 | 使用者於 2026-10-17 回報通過；證據未附。 |
| 從舊版經真實 HTTPS 端點更新至新版 updater-signed artifact | 使用者於 2026-10-17 回報通過：`0.0.9` → `0.1.0`，使用隔離的 `https://localhost:48765/latest.json`。本機測試包：`artifacts/update-acceptance/localhost-20261016`（Git 忽略）；新版 installer SHA-256：`561f406708bc1ce383dc353f3c9d54d6e4f5769bb11eb48bb7b5b0b6959cfd7d`。Windows build、測試帳號細節與畫面／日誌尚未附上；正式 GitHub 端點需發布時另驗。 |
| 更新／下載中斷與離線復原 | 使用者於 2026-10-17 回報通過；證據未附。 |
| 降版與未來 schema 被拒絕且不寫入資料 | 使用者於 2026-10-17 回報通過；證據未附。 |

更新驗收要使用兩個不同 SemVer build 與實際內嵌公鑰；只改 `latest.json`
不算更新測試。保留舊版 installer、兩版 manifest 與 app-data 備份。
可依照[隔離 HTTPS updater 驗收流程](update-acceptance.zh-TW.md)準備兩版本測試，
不必變更正式端點。

0.2.0 的隔離更新驗收使用 `artifacts/update-acceptance/Beatforge-0.1.0-to-0.2.0-20261105-032102.zip`。使用者於 2026-11-05 回報正常更新、下載中斷及離線復原／重試均通過；測試在日常 Windows 帳號執行。使用者決定不將一次性帳號或 VM 重測列為 0.2.0 的必要條件。此結果未涵蓋乾淨環境安裝，且尚無畫面或日誌證據；正式 GitHub updater 端點須另驗。前述生命週期腳本的一次性環境限制不變。

0.3.0 未簽 Windows 發行者憑證的本機驗收安裝檔，來自乾淨提交 `8e0144c0355200c1db1bf85c85fe3e1d626d0313`，SHA-256 為 `35342ea3ab361aa1171462d2b12d762e1a1ed7ea79c1a96f17db974ffc022e31`。使用者回報在另一台裝置上功能沒有問題，進一步測試後明確同意 0.3-09 整合及實機驗收通過。乾淨帳號、修復、終端視窗與模型／LoRA 個別證據未附；正式更新端點與公開發布決策仍屬 0.3-10。

### 0.3-10 發布準備紀錄（2026-12-24 UTC）

| 項目 | 目前紀錄 | 發布前仍需完成 |
| --- | --- | --- |
| 中英文使用說明、模型／LoRA 相容表、第三方聲明、已知問題與版本說明 | 已按 0.3.0 功能更新；模型卡的授權標示與 V30／V31 條款疑義已記錄。 | 從最終提交重跑文件、授權與完整發版檢查。 |
| 跨裝置功能驗收 | 使用者已接受 0.3-09；上述安裝檔為本機驗收用，非公開發行檔。 | 若新提交含執行碼變更，重新進行相應實機驗收。 |
| 乾淨 Windows 安裝生命週期 | 第二台電腦有功能驗收，但沒有確認為全新帳號／VM，也沒有安裝、重裝及解除安裝紀錄。 | 在**沒有既存 Beatforge 安裝或資料的一次性帳號／VM**執行 `./scripts/Test-WindowsInstallerLifecycle.ps1 -ArtifactDirectory <候選版產物目錄> -DisposableEnvironment -AllowUnsigned`（僅 unsigned 候選版加最後參數），保存 JSON、Windows build、帳號／VM、測試者及畫面／日誌。 |
| 正式更新網址 | 2026-12-24 UTC 讀取程式設定的 `https://github.com/RRJJ0/Beatforge/releases/latest/download/latest.json`，回傳 `version: 0.2.0`，下載 URL 指向 `v0.2.0` 安裝檔；這只確認舊版端點可讀。 | 0.3.0 產物、簽章及下載 URL 就位後，從舊版經**正式端點**更新到 0.3.0，記錄更新前後版本、簽章、資料保留與證據。 |
| V30／V31 權重條款 | 上游模型卡沒有明確可用的權重授權。程式只接受使用者自行取得後匯入，不下載、鏡像或附帶權重；LoRA 的 MIT 標示不涵蓋底模。 | 版本負責人記錄是否在此界線下發布匯入功能，或調整公開版本範圍；不能把手動匯入視為授權已解決。 |
| 正式候選版與公開發布 | 目前只有來自 `8e0144c` 的 unsigned 本機驗收產物。 | 用乾淨最終提交、長期保管且對應內嵌公鑰的 updater 私鑰建置公開候選版，核對 checksum、簽章、授權與 FFmpeg，再依本手冊決定發布。 |

生命週期腳本會安裝、啟動、重裝及解除安裝程式，並留下測試資料供檢查；請勿在日常使用帳號執行。正式端點在 0.3.0 發布前仍指向 0.2.0，因此不能預先標為 0.3.0 更新通過。

## 回退與修復

候選版失敗時，先停止發布其 manifest，保留 artifact 與證據。只有在版本不低於
本機資料 schema 時才可恢復前一個可用 installer；程式會阻擋不安全的降版。
不得為了啟動舊版而刪除 `%APPDATA%\com.beatforge.desktop`。應先備份資料，
再以修復後的新版本或經審查的資料遷移處理。Runtime／模型失敗可在 **模型**
頁重試，已驗證的 cache 可離線重用。修復 installer 時重跑同一個已驗證版本，
並確認歷史和輸出保留。

正式發布批准需另行記錄；建置腳本無法證明 GUI 行為、osu! Editor 品質或公開
更新端點可用。
