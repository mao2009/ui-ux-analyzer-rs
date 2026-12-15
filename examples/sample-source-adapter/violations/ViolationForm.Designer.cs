namespace UiUxSamples
{
    partial class ViolationForm
    {
        private System.ComponentModel.IContainer components = null;

        private void InitializeComponent()
        {
            this.btnSearch = new System.Windows.Forms.Button();
            this.btnEdit = new System.Windows.Forms.Button();
            this.btnDelete = new System.Windows.Forms.Button();
            this.txtDynamic = new System.Windows.Forms.TextBox();
            // this.btnGhost = new System.Windows.Forms.Button();
            /* this.btnGhost2 = new System.Windows.Forms.Button(); */
            this.SuspendLayout();
            //
            // btnSearch
            //
            this.btnSearch.Name = "btnSearch";
            this.btnSearch.TabIndex = 1;
            this.btnSearch.Text = "検索";
            //
            // btnEdit
            //
            this.btnEdit.AccessibleName = "編集";
            this.btnEdit.Name = "btnEdit";
            this.btnEdit.TabIndex = 1;
            this.btnEdit.Text = "編集する";
            //
            // btnDelete
            //
            this.btnDelete.AccessibleName = "削除する";
            this.btnDelete.Name = "btnDelete";
            this.btnDelete.TabIndex = 2;
            this.btnDelete.Text = "削除する";
            this.btnDelete.Click += new System.EventHandler(this.btnDelete_Click);
            //
            // txtDynamic
            //
            this.txtDynamic.Name = "txtDynamic";
            this.txtDynamic.TabIndex = 3;
            this.txtDynamic.Text = resources.GetString("txtDynamic.Text");
            //
            // ViolationForm
            //
            this.Controls.Add(this.btnSearch);
            this.Controls.Add(this.btnEdit);
            this.Controls.Add(this.btnDelete);
            this.Controls.Add(this.txtDynamic);
            this.Name = "ViolationForm";
            this.Text = "削除";
            this.ResumeLayout(false);
        }

        private System.Windows.Forms.Button btnSearch;
        private System.Windows.Forms.Button btnEdit;
        private System.Windows.Forms.Button btnDelete;
        private System.Windows.Forms.TextBox txtDynamic;
    }
}
