export interface ToastMessage {
  id: number;
  text: string;
  kind: 'success' | 'error' | 'info';
}

export function ToastStack({ items }: { items: ToastMessage[] }) {
  if (items.length === 0) return null;
  return (
    <div className="toast-stack">
      {items.map((t) => (
        <div key={t.id} className={`toast-item ${t.kind}`}>
          {t.text}
        </div>
      ))}
    </div>
  );
}
