import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { Braces, FileCode, FileText, FolderOpen, Printer } from "lucide-react";
import { api, type TestResult, type Verdict } from "../api";
import { Button, Card, ErrorText, message } from "../ui/parts";

/** Prints the saved-report layout from a hidden frame, so the app itself never shows on paper. */
function printReport(html: string) {
  document.getElementById("print-frame")?.remove();
  const frame = document.createElement("iframe");
  frame.id = "print-frame";
  frame.title = "Report";
  frame.className = "fixed size-0 border-0";
  frame.srcdoc = html;
  frame.onload = () => {
    frame.contentWindow?.focus();
    frame.contentWindow?.print();
  };
  document.body.append(frame);
}

export default function Reports({ verdict, tests }: { verdict: Verdict; tests: TestResult[] }) {
  const [beside, setBeside] = useState("");
  const [folder, setFolder] = useState<string | null>(null);
  const [saved, setSaved] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const attempt = async (work: () => Promise<void>) => {
    setError(null);
    try {
      await work();
    } catch (e) {
      setError(message(e));
    }
  };
  useEffect(() => void attempt(async () => setBeside(await api.defaultFolder())), []);

  const save = (format: "html" | "json") =>
    attempt(async () => {
      setSaved(null);
      setSaved(await api.saveReport(format, folder, tests));
    });
  const choose = () =>
    attempt(async () => {
      const picked = await open({ directory: true, title: "Choose a folder for reports" });
      if (picked) setFolder(picked);
    });

  return (
    <div className="mx-auto flex max-w-[760px] flex-col gap-4">
      <Card title="Save a report" icon={FileText}>
        <p className="text-soft">
          Current result: {verdict.label}
          {verdict.provisional && `, provisional, ${verdict.coverage}% checked`}. The report holds the serial number, every reading, test results and notes for the seller.
        </p>
        <div className="mt-4 flex items-center gap-3 rounded-lg border border-line bg-raised p-3">
          <div className="min-w-0 flex-1">
            <p className="text-[12px] text-soft">{folder ? "Folder" : "Folder: beside SpecVerdict.exe"}</p>
            <p className="font-mono text-[13px] break-all select-text">{folder ?? beside}</p>
          </div>
          <Button onClick={choose}>
            <FolderOpen size={18} strokeWidth={1.6} />
            Change
          </Button>
        </div>
        <div className="mt-4 flex gap-2.5">
          <Button kind="primary" onClick={() => save("html")}>
            <FileCode size={18} strokeWidth={1.6} />
            Save HTML
          </Button>
          <Button onClick={() => save("json")}>
            <Braces size={18} strokeWidth={1.6} />
            Save JSON
          </Button>
          <Button onClick={() => attempt(async () => printReport(await api.reportHtml(tests)))}>
            <Printer size={18} strokeWidth={1.6} />
            Print or save as PDF
          </Button>
        </div>
        {saved && (
          <div role="status" className="mt-4 flex items-center gap-3 rounded-lg border border-tint-line bg-tint p-3">
            <div className="min-w-0 flex-1">
              <p className="text-[13px] text-pass">Report saved</p>
              <p className="font-mono text-[12px] break-all select-text">{saved}</p>
            </div>
            <Button onClick={() => attempt(() => revealItemInDir(saved))}>Show in folder</Button>
          </div>
        )}
        {error && <div className="mt-4"><ErrorText>{error}</ErrorText></div>}
      </Card>
    </div>
  );
}
