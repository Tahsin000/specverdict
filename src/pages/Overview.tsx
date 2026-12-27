import { ClipboardList, ListChecks, MessageSquareText } from "lucide-react";
import type { Check, Status, Verdict } from "../api";
import { Button, Card, StatusTag } from "../ui/parts";

const COLOR = { recommended: "text-pass", negotiate: "text-warning", avoid: "text-critical" };
const ORDER: Status[] = ["critical", "warning", "note", "unknown", "pass"];

export default function Overview({ verdict, onOpenTests }: { verdict: Verdict; onOpenTests: () => void }) {
  const sorted = [...verdict.checks].sort((a, b) => ORDER.indexOf(a.status) - ORDER.indexOf(b.status));
  const advice = sorted.filter((c): c is Check & { advice: string } => c.advice !== null);
  const open = verdict.checks.filter((c) => c.status === "unknown").length;
  const color = COLOR[verdict.level];

  return (
    <div className="mx-auto flex max-w-[1100px] flex-col gap-4">
      <Card>
        <div className="flex items-center gap-8">
          <div className={`font-mono text-[56px] leading-none font-semibold ${color}`}>
            {verdict.score ?? "--"}
            <span className="text-[16px] font-normal text-soft"> / 100</span>
          </div>
          <div className="min-w-0 flex-1">
            <h2 className={`text-[22px] font-semibold ${color}`}>
              {verdict.label}
              {verdict.provisional && <span className="ml-2.5 text-[14px] font-normal text-soft">Provisional</span>}
            </h2>
            <p className="mt-1 text-soft">
              {verdict.provisional
                ? `${open} of ${verdict.checks.length} checks have no answer yet. The score covers only the checks that do.`
                : "Every check has an answer."}
            </p>
            <div className="mt-3 flex items-center gap-3 text-[12px] text-soft">
              <div className="h-1.5 w-56 overflow-hidden rounded-full bg-line">
                <div className="h-full bg-info" style={{ width: `${verdict.coverage}%` }} />
              </div>
              <span className="font-mono">{verdict.coverage}% checked</span>
            </div>
          </div>
          <Button onClick={onOpenTests}>
            <ClipboardList size={18} strokeWidth={1.6} />
            Open tests
          </Button>
        </div>
      </Card>

      <div className="grid grid-cols-5 items-start gap-4">
        <div className="col-span-3">
          <Card title="Checks" icon={ListChecks}>
            <ul className="divide-y divide-line">
              {sorted.map((c) => (
                <li key={c.id} className="flex items-start gap-4 py-2.5 first:pt-0 last:pb-0">
                  <div className="min-w-0 flex-1">
                    <p className="font-medium">{c.title}</p>
                    <p className="text-[13px] break-words text-soft select-text">{c.detail}</p>
                  </div>
                  <StatusTag status={c.status} />
                </li>
              ))}
            </ul>
          </Card>
        </div>
        <div className="col-span-2">
          <Card title="Raise with the seller" icon={MessageSquareText}>
            {advice.length === 0 ? (
              <p className="text-soft">Nothing found so far.</p>
            ) : (
              <ul className="flex flex-col gap-3.5">
                {advice.map((c) => (
                  <li key={c.id}>
                    <p className="font-medium">{c.title}</p>
                    <p className="text-[13px] text-soft select-text">{c.advice}</p>
                  </li>
                ))}
              </ul>
            )}
          </Card>
        </div>
      </div>
    </div>
  );
}
