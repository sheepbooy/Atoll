export interface PreparedArtworkBackdrop {
  isDark: boolean;
  washUrl: string | null;
}

const SAMPLE_SIZE = 24;
const WASH_SIZE = 128;

// Pre-compute mean luminance and a softly blurred, saturated wash off-screen
// so runtime backdrop transitions avoid live CSS filter rasterization costs.
export function prepareArtworkBackdrop(base64: string): Promise<PreparedArtworkBackdrop> {
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => {
      try {
        const sampleCanvas = document.createElement("canvas");
        sampleCanvas.width = SAMPLE_SIZE;
        sampleCanvas.height = SAMPLE_SIZE;
        const sampleCtx = sampleCanvas.getContext("2d");
        if (!sampleCtx) {
          resolve({ isDark: false, washUrl: null });
          return;
        }
        sampleCtx.drawImage(img, 0, 0, SAMPLE_SIZE, SAMPLE_SIZE);
        const { data } = sampleCtx.getImageData(0, 0, SAMPLE_SIZE, SAMPLE_SIZE);
        let luminance = 0;
        for (let i = 0; i < data.length; i += 4) {
          luminance += 0.2126 * data[i] + 0.7152 * data[i + 1] + 0.0722 * data[i + 2];
        }
        const isDark = luminance / (data.length / 4) / 255 < 0.3;

        let washUrl: string | null = null;
        try {
          const washCanvas = document.createElement("canvas");
          washCanvas.width = WASH_SIZE;
          washCanvas.height = WASH_SIZE;
          const washCtx = washCanvas.getContext("2d");
          if (washCtx) {
            washCtx.imageSmoothingEnabled = true;
            washCtx.imageSmoothingQuality = "high";
            if ("filter" in washCtx) {
              washCtx.filter = "blur(14px) saturate(1.45)";
            }
            // Overscan past canvas edges so blurred borders never darken with alpha bleed.
            washCtx.drawImage(sampleCanvas, -24, -24, WASH_SIZE + 48, WASH_SIZE + 48);
            washUrl = washCanvas.toDataURL("image/jpeg", 0.82);
          }
        } catch {
          washUrl = null;
        }

        resolve({ isDark, washUrl });
      } catch {
        resolve({ isDark: false, washUrl: null });
      }
    };
    img.onerror = () => resolve({ isDark: false, washUrl: null });
    img.src = `data:image/jpeg;base64,${base64}`;
  });
}

// Mean-luminance test so dark covers can relax the backdrop scrim instead of
// collapsing into a dead black slab.
export async function sampleArtworkIsDark(base64: string): Promise<boolean> {
  const { isDark } = await prepareArtworkBackdrop(base64);
  return isDark;
}
