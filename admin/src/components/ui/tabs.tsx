import { cn } from "@/lib/utils";

export function Tabs({
  value,
  onValueChange,
  items,
}: {
  value: string;
  onValueChange: (value: string) => void;
  items: Array<{ value: string; label: string; count?: number }>;
}) {
  return (
    <div className="inline-flex rounded-lg border border-border bg-muted/60 p-1 shadow-[inset_0_1px_0_rgb(77_163_255/0.08)]">
      {items.map((item) => (
        <button
          key={item.value}
          type="button"
          onClick={() => onValueChange(item.value)}
          className={cn(
            "rounded-md px-4 py-2 text-sm font-medium transition-colors",
            value === item.value
              ? "bg-primary/15 text-primary shadow-[0_0_16px_rgb(77_163_255/0.2)]"
              : "text-muted-foreground hover:text-foreground",
          )}
        >
          {item.label}
          {item.count !== undefined ? (
            <span className="ml-2 rounded-full bg-primary/15 px-2 py-0.5 text-xs text-primary">
              {item.count}
            </span>
          ) : null}
        </button>
      ))}
    </div>
  );
}
