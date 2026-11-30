/** Shows a `record-importer`'s dialog for a picked file, with its {@link ImporterHost}. */

import { useMemo, type ComponentType } from "react";
import { Modal } from "@mantine/core";
import { invoke } from "@tauri-apps/api/core";
import type { ImportDialogProps, ImporterHost, ImportResult, PickedFile } from "imp-lab-ui";
import type { LoadedImporter } from "./extensionUi";
import { GraphErrorBoundary } from "./GraphErrorBoundary";

/** An import in progress: the importer and the file the user picked. */
export type PendingImport = { importer: LoadedImporter; file: PickedFile };

type Props = {
  pending: PendingImport | null;
  setStatus: (text: string) => void;
  /** The dialog finished: a result to open as a new record, or `null` when cancelled. */
  onDone: (pending: PendingImport, result: ImportResult<unknown> | null) => void;
};

export function ImportDialogModal({ pending, setStatus, onDone }: Props) {
  const host = useMemo<ImporterHost | null>(
    () =>
      pending && {
        params: pending.importer.params,
        componentId: pending.importer.id,
        setStatus,
        requestService: async (serviceId, request) => {
          const reply = await invoke<unknown>("service_request", {
            serviceId,
            requestJson: JSON.stringify(request),
          });
          return typeof reply === "string" ? (JSON.parse(reply) as unknown) : reply;
        },
      },
    [pending, setStatus],
  );

  const Dialog = pending?.importer.implementation.Dialog as
    | ComponentType<ImportDialogProps<unknown>>
    | undefined;
  return (
    <Modal
      opened={pending !== null}
      onClose={() => pending && onDone(pending, null)}
      title={pending ? `Import ${pending.file.name}` : ""}
      size="lg"
    >
      {pending && host && Dialog && (
        <GraphErrorBoundary resetKey={pending.file.path} what={`${pending.importer.label} import`}>
          <Dialog file={pending.file} host={host} onDone={(result) => onDone(pending, result)} />
        </GraphErrorBoundary>
      )}
    </Modal>
  );
}
