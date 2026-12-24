import { AnimatePresence, motion } from "motion/react";
import { KeychainNotice } from "./components/KeychainNotice";
import { Sidebar, Toasts } from "./components/Shell";
import { AppProvider, useApp } from "./lib/state";
import { QueueProvider } from "./lib/queue";
import { RecorderProvider } from "./lib/recorder";
import { HistoryPage } from "./pages/History";
import { ProvidersPage } from "./pages/Providers";
import { RecordPage } from "./pages/Record";
import { TranscribePage } from "./pages/Transcribe";

function Pages() {
  const { page } = useApp();
  return (
    <main className="scroll-soft relative min-w-0 flex-1 overflow-y-auto overflow-x-hidden px-6">
      <AnimatePresence mode="wait" initial={false}>
        <motion.div
          key={page}
          initial={{ opacity: 0, y: 6, filter: "blur(2px)" }}
          animate={{ opacity: 1, y: 0, filter: "blur(0px)" }}
          exit={{ opacity: 0, y: -4, filter: "blur(2px)", transition: { duration: 0.12 } }}
          transition={{ duration: 0.22, ease: [0.23, 1, 0.32, 1] }}
          className="min-h-full"
        >
          {page === "transcribe" && <TranscribePage />}
          {page === "record" && <RecordPage />}
          {page === "history" && <HistoryPage />}
          {page === "providers" && <ProvidersPage />}
        </motion.div>
      </AnimatePresence>
    </main>
  );
}

export default function App() {
  return (
    <AppProvider>
      <RecorderProvider>
        <QueueProvider>
          <div className="flex h-full gap-2.5 p-2.5 pr-0">
            <Sidebar />
            <Pages />
          </div>
          <Toasts />
          <KeychainNotice />
        </QueueProvider>
      </RecorderProvider>
    </AppProvider>
  );
}
