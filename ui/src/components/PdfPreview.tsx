import { useEffect, useState } from "react";
import { base64ToBytes } from "../lib/resultView";

export function PdfPreview({ base64, title }: { base64: string; title: string }) {
  const [url, setUrl] = useState<string | null>(null);

  useEffect(() => {
    try {
      const bytes = base64ToBytes(base64);
      const copy = new Uint8Array(bytes.byteLength);
      copy.set(bytes);
      const blob = new Blob([copy], { type: "application/pdf" });
      const objUrl = URL.createObjectURL(blob);
      setUrl(objUrl);
      return () => URL.revokeObjectURL(objUrl);
    } catch {
      setUrl(null);
    }
  }, [base64]);

  if (!url) return null;

  return (
    <iframe
      title={`${title} PDF preview`}
      src={url}
      className="h-[380px] w-full rounded-md bg-white"
      style={{ border: "1px solid var(--border-subtle)" }}
    />
  );
}
