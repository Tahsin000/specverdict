import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Check, ClipboardList, Copy, Cpu, FileText, Gauge, Moon, RefreshCw, ShieldAlert, ShieldCheck, Sun } from "lucide-react";
import { api, modelName, type Host, type Scan, type TestResult, type Verdict } from "./api";
import { Button, ErrorText, message } from "./ui/parts";
import Overview from "./pages/Overview";
import Specs from "./pages/Specs";
import Tests, { emptyResults } from "./pages/Tests";
import Reports from "./pages/Reports";

const PAGES = [
  { id: "overview", label: "Overview & Verdict", icon: Gauge },
  { id: "specs", label: "Hardware Specs", icon: Cpu },
  { id: "tests", label: "Interactive Tests", icon: ClipboardList },
  { id: "reports", label: "Reports & Export", icon: FileText },
] as const;
export type PageId = (typeof PAGES)[number]["id"];

export default function App() {
  const [page, setPage] = useState<PageId>("overview");
  const [scan, setScan] = useState<Scan | null>(null);
  const [verdict, setVerdict] = useState<Verdict | null>(null);
  const [tests, setTests] = useState<TestResult[]>(emptyResults);
  const [progress, setProgress] = useState<number | null>(null);
  const [host, setHost] = useState<Host | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [light, setLight] = useState(false);
  const [copied, setCopied] = useState(false);
  const started = useRef(false);

  const runScan = useCallback(async () => {
    setProgress(0);
    setError(null);
    try {
      setScan(await api.scan());
    } catch (e) {
      setError(message(e));
    } finally {
      setProgress(null);
    }
  }, []);

  useEffect(() => {
    const stop = listen<[number, number]>("scan-progress", ({ payload: [done, total] }) => setProgress(done / total));
    if (!started.current) {
      started.current = true;
      api.host().then(setHost, (e) => setError(message(e)));
      void runScan();
    }
    return () => void stop.then((off) => off());
  }, [runScan]);

  // Every new scan or test result produces a new verdict. Late answers are dropped.
  useEffect(() => {
    if (!scan) return;
    let current = true;
    api.evaluate(tests).then(
      (v) => current && setVerdict(v),
      (e) => current && setError(message(e)),
    );
    return () => {
      current = false;
    };
  }, [scan, tests]);

  useEffect(() => {
    document.documentElement.dataset.theme = light ? "light" : "dark";
    getCurrentWindow()
      .setTheme(light ? "light" : "dark")
      .catch((e) => setError(message(e)));
  }, [light]);

  const elevate = () => api.restartElevated().catch((e) => setError(message(e)));
  const serial = scan?.system.bios.status === "ok" ? scan.system.bios.value.serial : null;
  const copySerial = async () => {
    if (!serial) return;
    try {
      await navigator.clipboard.writeText(serial);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch (e) {
      setError(message(e));
    }
  };

  return (
    <div className="flex h-full">
      <aside className="flex w-[232px] shrink-0 flex-col border-r border-line bg-sidebar p-3">
        <div className="mb-5 flex items-center gap-2.5 px-2 pt-2">
          <img src="/SpecVerdict.svg" alt="" className="size-8 rounded-lg ring-1 ring-line-strong" />
          <span className="text-[15px] font-semibold">SpecVerdict</span>
          <span className="ml-auto rounded-md border border-line px-1.5 py-0.5 font-mono text-[11px] text-soft">v1.0</span>
        </div>
        <nav className="flex flex-col gap-1">
          {PAGES.map(({ id, label, icon: Icon }) => (
            <button
              key={id}
              type="button"
              aria-current={page === id ? "page" : undefined}
              onClick={() => setPage(id)}
              className={`relative flex h-10 items-center gap-2.5 rounded-lg border px-3 text-left text-[13px] transition-colors ${
                page === id
                  ? "border-tint-line bg-tint font-medium text-text before:absolute before:inset-y-2.5 before:left-0 before:w-0.5 before:rounded-full before:bg-brand"
                  : "border-transparent text-soft hover:bg-raised hover:text-text"
              }`}
            >
              <Icon size={18} strokeWidth={1.6} />
              {label}
            </button>
          ))}
        </nav>
        <div className="mt-auto flex flex-col gap-2">
          {host?.platform === "windows" && (
            <div className="rounded-lg border border-line p-3">
              <p className="flex items-center gap-2 text-[13px]">
                {host.elevated ? <ShieldCheck size={15} strokeWidth={1.6} className="text-pass" /> : <ShieldAlert size={15} strokeWidth={1.6} className="text-warning" />}
                {host.elevated ? "Administrator" : "Standard User"}
              </p>
              {!host.elevated && (
                <>
                  <p className="mt-1.5 text-[12px] leading-snug text-soft">Drive wear and hours need Administrator. Restarting clears test results.</p>
                  <Button className="mt-2.5 w-full" onClick={elevate}>
                    Restart as Administrator
                  </Button>
                </>
              )}
            </div>
          )}
          <Button onClick={() => setLight(!light)}>
            {light ? <Moon size={18} strokeWidth={1.6} /> : <Sun size={18} strokeWidth={1.6} />}
            {light ? "Dark theme" : "Light theme"}
          </Button>
        </div>
      </aside>

      <div className="flex min-w-0 flex-1 flex-col">
        <header className="relative flex h-[60px] shrink-0 items-center gap-6 border-b border-line bg-sidebar px-6">
          <div className="min-w-0">
            <h1 className="truncate text-[15px] font-semibold">{scan ? modelName(scan) : progress === null ? "No scan yet" : "Reading hardware"}</h1>
            {scan && (
              <p className="flex items-center gap-4 text-[12px] text-soft">
                {serial ? (
                  <button type="button" onClick={copySerial} title="Copy serial number" className="flex items-center gap-1.5 hover:text-text">
                    Serial <span className="font-mono">{serial}</span>
                    {copied ? <Check size={15} strokeWidth={1.6} className="text-pass" /> : <Copy size={15} strokeWidth={1.6} />}
                  </button>
                ) : (
                  <span>Serial not set by the manufacturer</span>
                )}
                <span>
                  Scanned <span className="font-mono">{scan.scannedAt}</span>
                </span>
              </p>
            )}
          </div>
          <Button kind="primary" className="ml-auto" disabled={progress !== null} onClick={runScan}>
            <RefreshCw size={18} strokeWidth={1.6} className={progress !== null ? "animate-spin" : ""} />
            {progress !== null ? "Scanning" : "Run Full Scan"}
          </Button>
          {progress !== null && (
            <div role="progressbar" aria-label="Scan progress" aria-valuenow={Math.round(progress * 100)} className="absolute inset-x-0 -bottom-px h-0.5 bg-line">
              <div className="h-full bg-info transition-[width]" style={{ width: `${Math.max(progress * 100, 4)}%` }} />
            </div>
          )}
        </header>
        <main className="min-h-0 flex-1 overflow-y-auto p-6">
          {error && (
            <div className="mb-4 rounded-[10px] border border-critical bg-card p-4">
              <ErrorText>{error}</ErrorText>
            </div>
          )}
          {page === "tests" ? (
            <Tests results={tests} onChange={setTests} mac={host?.platform === "mac"} />
          ) : !scan || !verdict ? (
            <p className="pt-24 text-center text-soft">{progress === null ? "Run a scan to see results." : "Reading hardware. This usually takes a few seconds."}</p>
          ) : page === "overview" ? (
            <Overview verdict={verdict} onOpenTests={() => setPage("tests")} />
          ) : page === "specs" ? (
            <Specs scan={scan} />
          ) : (
            <Reports verdict={verdict} tests={tests} mac={scan.platform === "mac"} />
          )}
        </main>
      </div>
    </div>
  );
}
