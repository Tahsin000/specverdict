import type { ButtonHTMLAttributes, ReactNode } from "react";
import { CircleAlert, CircleCheck, CircleDashed, Info, TriangleAlert, type LucideIcon } from "lucide-react";
import type { Status } from "../api";

export const STATUS: Record<Status, { label: string; color: string; icon: LucideIcon }> = {
  pass: { label: "Pass", color: "text-pass", icon: CircleCheck },
  note: { label: "Note", color: "text-info", icon: Info },
  warning: { label: "Warning", color: "text-warning", icon: TriangleAlert },
  critical: { label: "Critical", color: "text-critical", icon: CircleAlert },
  unknown: { label: "Not checked", color: "text-soft", icon: CircleDashed },
};

export function StatusTag({ status }: { status: Status }) {
  const { label, color, icon: Icon } = STATUS[status];
  return (
    <span className={`inline-flex shrink-0 items-center gap-1.5 text-[13px] font-medium ${color}`}>
      <Icon size={15} strokeWidth={1.6} />
      {label}
    </span>
  );
}

export function Card({ title, icon: Icon, action, children }: { title?: string; icon?: LucideIcon; action?: ReactNode; children: ReactNode }) {
  return (
    <section className="rounded-[10px] border border-line bg-card p-5 transition-colors hover:border-line-strong">
      {title && (
        <header className="mb-3.5 flex items-center gap-2.5">
          {Icon && <Icon size={20} strokeWidth={1.6} className="text-soft" />}
          <h2 className="text-[15px] font-semibold">{title}</h2>
          <div className="ml-auto">{action}</div>
        </header>
      )}
      {children}
    </section>
  );
}

const KINDS = {
  primary: "bg-brand text-on-brand hover:bg-brand-hover border-transparent font-semibold",
  plain: "bg-raised text-text border-line hover:border-line-strong",
  on: "bg-tint text-brand border-tint-line",
  issue: "bg-raised text-critical border-critical",
};

export function Button({ kind = "plain", className = "", ...rest }: ButtonHTMLAttributes<HTMLButtonElement> & { kind?: keyof typeof KINDS }) {
  return (
    <button
      type="button"
      className={`inline-flex h-9 items-center justify-center gap-2 rounded-lg border px-3.5 text-[13px] whitespace-nowrap transition-colors disabled:opacity-50 ${KINDS[kind]} ${className}`}
      {...rest}
    />
  );
}

export function ErrorText({ children }: { children: ReactNode }) {
  return (
    <p role="alert" className="flex items-start gap-2 text-[13px] text-critical select-text">
      <CircleAlert size={15} strokeWidth={1.6} className="mt-0.5 shrink-0" />
      <span>{children}</span>
    </p>
  );
}

export const message = (e: unknown) => (e instanceof Error ? e.message : String(e));
