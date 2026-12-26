// What an AI tool wants to change of the rules, for the user to decide on.
import { View } from "nsh";
import type { Proposal } from "app-native";
import { decide, deciding, dismissProposal, proposal, proposalProblem } from "./agent";
import { counted, t } from "./i18n";
import { openPage, setRulesView } from "./navigation";
import { Button } from "./ui/button";
import { Dialog } from "./ui/dialog";
import { Label } from "./ui/label";
import { Problem, Tall } from "./ui/layout";

export function ProposalDialog() {
  return (
    <Dialog open={proposal() !== null} accessibilityLabel={t("proposalDialog.title")} onClose={turnDown}>
      <If when={proposal()}>{(wanted) => <Changes of={wanted()} />}</If>
    </Dialog>
  );
}

/** Closing it any other way changes nothing either. */
function turnDown() {
  if (proposalProblem()) return dismissProposal();
  void decide(false);
}

function Changes(props: { of: Proposal }) {
  const agree = async () => {
    // Where the changes are seen, and can be taken back.
    setRulesView("rules");
    openPage("rules");
    await decide(true);
  };
  return (
    <>
      <View class="gap-1">
        <Label kind="title">
          {t("proposalDialog.titleCount", { changes: counted("change", props.of.changes.length) })}
        </Label>
        <Label kind="detail" class="select-text">
          {t("proposalDialog.reason", { reason: props.of.reason || t("proposalDialog.noReason") })}
        </Label>
      </View>
      <Tall>
        <Each of={props.of.changes} key="index">
          {(change, i) => <Label class="select-text">{`${i() + 1}. ${change()}`}</Label>}
        </Each>
      </Tall>
      <Problem text={proposalProblem()} />
      <Label kind="note">
        {t("proposalDialog.effect", {
          connections: props.of.closesConnections ? t("proposalDialog.closes") : t("proposalDialog.keeps"),
        })}
      </Label>
      <View class="flex-row justify-end gap-2">
        <Button
          testID="decline-changes"
          label={proposalProblem() ? t("common.close") : t("proposalDialog.reject")}
          onPress={turnDown}
        />
        <If when={!proposalProblem()}>
          <Button
            testID="apply-changes"
            variant="primary"
            label={t("proposalDialog.apply")}
            busy={deciding()}
            onPress={() => void agree()}
          />
        </If>
      </View>
    </>
  );
}
