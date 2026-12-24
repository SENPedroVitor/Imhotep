import type { ComponentProps } from "react";
export function Button({
  variant,
  ...props
}: ComponentProps<"button"> & { variant: "primary" | "quiet" }) {
  return <button data-product={variant} {...props} />;
}
