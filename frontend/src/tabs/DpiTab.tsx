import { useEffect, useState } from 'react';
import { Cpu } from 'lucide-react';
import { apiJson } from '../api';

export function DpiTab() {
  const [message, setMessage] = useState('Модуль ByeDPI временно отключён (заглушка)');

  useEffect(() => {
    apiJson<{ message?: string }>('/api/dpi/status')
      .then((res) => {
        if (res.message) setMessage(res.message);
      })
      .catch(() => {});
  }, []);

  return (
    <div className="card">
      <div className="card-header">
        <h3 className="card-title">
          <Cpu size={16} /> Тюнер DPI (ByeDPI)
        </h3>
        <span className="badge-pill yellow">Заглушка</span>
      </div>
      <p style={{ margin: 0, color: 'var(--text-muted)', lineHeight: 1.55 }}>
        {message}. Бэкенд управления, бенчмарка и авто-подбора ByeDPI вырезан для минимизации
        потребления памяти и процессов на роутере.
      </p>
    </div>
  );
}
