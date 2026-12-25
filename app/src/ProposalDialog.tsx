// What an AI tool wants to change of the rules, for the user to decide on.
import { View } from "nsh";
import type { Proposal } from "app-native";
import { decide, deciding, dismissProposal, proposal, proposalProblem } from "./agent";
import { openPage, setRulesView } from "./navigation";
import { Button } from "./ui/button";
import { Dialog } from "./ui/dialog";
import { Label } from "./ui/label";
import { Problem, Tall } from "./ui/layout";

export function ProposalDialog() {
  return (
    <Dialog open={proposal() !== null} accessibilityLabel="AI 工具想修改规则" onClose={turnDown}>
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
        <Label kind="title">{`AI 工具想修改规则：${props.of.changes.length} 处`}</Label>
        <Label kind="detail" class="select-text">{`它写的理由：${props.of.reason || "没有写"}`}</Label>
      </View>
      <Tall>
        <Each of={props.of.changes} key="index">
          {(change, i) => <Label class="select-text">{`${i() + 1}. ${change()}`}</Label>}
        </Each>
      </Tall>
      <Problem text={proposalProblem()} />
      <Label kind="note">
        {`全部应用，或都不改。应用前自动备份，之后可以撤销。${props.of.closesConnections ? "现有连接会断开一次。" : "现有连接不会断开。"}`}
      </Label>
      <View class="flex-row justify-end gap-2">
        <Button testID="decline-changes" label={proposalProblem() ? "关闭" : "不应用"} onPress={turnDown} />
        <If when={!proposalProblem()}>
          <Button
            testID="apply-changes"
            variant="primary"
            label="应用"
            busy={deciding()}
            onPress={() => void agree()}
          />
        </If>
      </View>
    </>
  );
}
