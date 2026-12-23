/** How much of a title has been watched. */
export function ProgressLine({ value }: { value: number }) {
  const percent = Math.round(value * 100);
  return (
    <div role="img" aria-label={`${percent}% watched`} className="h-1 overflow-hidden rounded-full bg-border">
      <div className="h-full bg-accent" style={{ width: `${percent}%` }} />
    </div>
  );
}
