import { useViewModel } from '../../state/store';

/** The title screen's picture (plan M11.1, Decision 2): the one image `content/menu.json`
 * names, covering the screen with its subject at `focus`, under a veil that fades from paper
 * on the left to clear on the right. The veil is its own element, so a darker picture can
 * get a darker veil in CSS alone. */
export function Backdrop() {
  const { src, focus } = useViewModel((vm) => vm.title.backdrop);
  return (
    <div className="backdrop" aria-hidden="true">
      {src && <img className="backdrop-image" src={src} alt="" style={{ objectPosition: focus }} />}
      <div className="backdrop-veil" />
    </div>
  );
}
