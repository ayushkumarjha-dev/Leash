import { X } from "lucide-react";
import { useEffect, useRef } from "react";

export interface LightboxImage {
  src: string;
  alt: string;
  title: string;
  caption?: string;
  width: number;
  height: number;
}

export function ImageLightbox({
  image,
  onClose,
}: {
  image: LightboxImage | null;
  onClose: () => void;
}) {
  const dialogRef = useRef<HTMLDivElement>(null);
  const closeButtonRef = useRef<HTMLButtonElement>(null);
  const returnFocusRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (!image) return;
    returnFocusRef.current =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const prevOverflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    closeButtonRef.current?.focus();

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
        return;
      }
      if (e.key === "Tab" && dialogRef.current) {
        const focusables = dialogRef.current.querySelectorAll<HTMLElement>(
          'button:not([disabled]), [href], [tabindex]:not([tabindex="-1"])',
        );
        if (focusables.length === 0) return;
        const first = focusables[0];
        const last = focusables[focusables.length - 1];
        if (e.shiftKey && document.activeElement === first) {
          e.preventDefault();
          last.focus();
        } else if (!e.shiftKey && document.activeElement === last) {
          e.preventDefault();
          first.focus();
        }
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      document.body.style.overflow = prevOverflow;
      returnFocusRef.current?.focus();
    };
  }, [image, onClose]);

  if (!image) return null;

  return (
    <div
      className="dark-surface fixed inset-0 z-50 flex items-center justify-center bg-[#141413]/90 p-4 sm:p-6"
      role="dialog"
      aria-modal="true"
      aria-labelledby="lightbox-title"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        ref={dialogRef}
        className="flex max-h-[92vh] w-full max-w-5xl flex-col overflow-hidden rounded-2xl border border-[#73726c] bg-[#1e1e1c] text-[#faf9f5]"
      >
        <div className="flex items-start justify-between gap-4 border-b border-[#73726c] px-4 py-3 sm:px-5">
          <div className="min-w-0">
            <h2 id="lightbox-title" className="text-sm font-semibold text-[#faf9f5]">
              {image.title}
            </h2>
            {image.caption && (
              <p className="mt-0.5 text-xs text-[#c2c0b6] leading-relaxed">{image.caption}</p>
            )}
          </div>
          <button
            ref={closeButtonRef}
            type="button"
            onClick={onClose}
            aria-label="Close enlarged screenshot"
            className="inline-flex min-h-[36px] shrink-0 items-center gap-1.5 rounded-full border border-[#73726c] bg-[#141413] px-3 py-1.5 text-xs font-medium text-[#faf9f5] hover:bg-[#30302e] cursor-pointer"
          >
            <X className="h-4 w-4" aria-hidden="true" focusable="false" />
            Close
          </button>
        </div>

        <div className="flex flex-1 items-center justify-center overflow-auto bg-[#faf9f5] p-3 sm:p-5">
          <img
            src={image.src}
            alt={image.alt}
            width={image.width}
            height={image.height}
            className="max-h-[74vh] w-auto max-w-full object-contain rounded-lg border border-[#7a7970]"
          />
        </div>
      </div>
    </div>
  );
}
