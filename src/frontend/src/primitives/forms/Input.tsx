import type { ComponentProps } from "react";
import { cn } from "../cn";
import { fieldVariants, type FieldSize } from "./fieldStyles";
import { useFieldControl } from "./FormField";

type Props = Omit<ComponentProps<"input">, "size"> & {
  size?: FieldSize;
  invalid?: boolean;
};

/**
 * Native <input>. Inside a FormField it picks up id, description and error
 * wiring. Autofill is off unless `autoComplete` asks for it: the browser would
 * keep what is typed and offer it in a window of its own over the field.
 */
export function Input({ size, invalid, id, required, className, ...rest }: Props) {
  const field = useFieldControl({ id, invalid, required });
  return <input autoComplete="off" className={cn(fieldVariants({ size }), "border-border", className)} {...field} {...rest} />;
}
