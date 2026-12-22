export function Spinner({ label = "Загрузка" }: { label?: string }) {
  return (
    <div className="spinner-wrap" role="status" aria-live="polite">
      <span className="spinner" aria-hidden="true" />
      <span>{label}</span>
    </div>
  );
}

export function SkeletonBlock({ height = 16, width = "100%" }: { height?: number; width?: string }) {
  return <span className="skeleton" style={{ height, width, display: "block" }} />;
}

export function SkeletonCard() {
  return (
    <div className="card skeleton-card">
      <SkeletonBlock width="55%" height={18} />
      <SkeletonBlock width="90%" />
      <SkeletonBlock width="70%" />
      <SkeletonBlock width="35%" height={12} />
    </div>
  );
}

export function EmptyState({
  title,
  description,
  action,
}: {
  title: string;
  description: string;
  action?: React.ReactNode;
}) {
  return (
    <div className="empty-state">
      <div className="empty-mark">◇</div>
      <h3>{title}</h3>
      <p>{description}</p>
      {action}
    </div>
  );
}

export function ErrorBanner({ message, onRetry }: { message: string; onRetry?: () => void }) {
  return (
    <div className="error-banner" role="alert">
      <span>{message}</span>
      {onRetry ? (
        <button type="button" className="link-btn" onClick={onRetry}>
          Повторить
        </button>
      ) : null}
    </div>
  );
}
