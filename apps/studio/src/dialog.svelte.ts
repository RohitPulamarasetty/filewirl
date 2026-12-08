/** One confirmation question at a time, answered by ConfirmDialog. */
export type Question = {
  title: string;
  body: string;
  /** The verb on the button that goes ahead, such as "Rename files". */
  action: string;
  /** The action removes or overwrites something that cannot be brought back. */
  danger?: boolean;
};

export const dialog = $state<{ current: (Question & { answer: (yes: boolean) => void }) | null }>({ current: null });

export function ask(question: Question): Promise<boolean> {
  dialog.current?.answer(false);
  return new Promise((resolve) => {
    dialog.current = {
      ...question,
      answer: (yes) => {
        dialog.current = null;
        resolve(yes);
      },
    };
  });
}
